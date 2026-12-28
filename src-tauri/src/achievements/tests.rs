use super::*;
use crate::db::{schema, task_repo};
use crate::progress::confirm_and_unlock;

fn database() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    schema::migrate(&db).unwrap();
    db
}

fn legacy(count: u32) -> Connection {
    let db = database();
    db.execute_batch(
        "DROP TABLE achievement_unlocks;
         DELETE FROM meta WHERE key='achievement_day_offset_minutes';
         UPDATE meta SET value='2' WHERE key='schema_version';",
    )
    .unwrap();
    for i in 0..count {
        let at = format!("2026-01-{:02}T04:00:00+00:00", i % 28 + 1);
        db.execute("INSERT INTO reminder_log(fired_at,action) VALUES(?1,'acked')", [at]).unwrap();
    }
    db
}

fn shown(db: &Connection) -> i64 {
    task_repo::log_reminder(db, "shown", None).unwrap();
    db.last_insert_rowid()
}

fn owned(db: &Connection) -> Vec<String> {
    unlocks(db).unwrap().into_iter().map(|u| u.id).collect()
}

#[test]
fn legacy_databases_backfill_once() {
    for (count, expected) in [
        (0, vec![]),
        (1, vec!["first_break"]),
        (4, vec!["first_break", "three_days"]),
        (5, vec!["first_break", "five_breaks", "three_days"]),
        (15, vec!["first_break", "five_breaks", "three_days"]),
        (30, vec!["first_break", "five_breaks", "thirty_breaks", "three_days"]),
        (60, vec!["first_break", "five_breaks", "thirty_breaks", "three_days"]),
    ] {
        let db = legacy(count);
        schema::migrate(&db).unwrap();
        let first = snapshot(&db).unwrap();
        schema::migrate(&db).unwrap();
        assert_eq!(snapshot(&db).unwrap(), first);
        assert_eq!(facts(&db).unwrap().confirmed, count);
        assert_eq!(owned(&db), expected);
        assert!(first.unlocks.iter().all(|u| u.source == "migration"));
    }
}

#[test]
fn confirmation_unlocks_once_and_rolls_back_on_failure() {
    let db = database();
    for action in ["skipped", "snoozed"] {
        let id = shown(&db);
        task_repo::log_reminder(&db, action, None).unwrap();
        assert!(confirm_and_unlock(&db, id).is_err());
    }
    let id = shown(&db);
    task_repo::log_reminder(&db, "completed", None).unwrap();
    assert!(owned(&db).is_empty());

    db.execute_batch(
        "CREATE TRIGGER fail_unlock BEFORE INSERT ON achievement_unlocks
         BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
    )
    .unwrap();
    assert!(confirm_and_unlock(&db, id).is_err());
    assert_eq!(facts(&db).unwrap().confirmed, 0);
    db.execute_batch("DROP TRIGGER fail_unlock;").unwrap();

    let (points, added) = confirm_and_unlock(&db, id).unwrap();
    assert_eq!(points, 1);
    assert_eq!(added, vec!["first_break"]);
    assert!(confirm_and_unlock(&db, id).is_err());
    let next = shown(&db);
    assert!(confirm_and_unlock(&db, next).unwrap().1.is_empty());
    assert_eq!(facts(&db).unwrap().active_days, 1);
}

#[test]
fn concurrent_confirmations_score_once() {
    let db = std::sync::Arc::new(parking_lot::Mutex::new(database()));
    let id = shown(&db.lock());
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let db = db.clone();
            std::thread::spawn(move || confirm_and_unlock(&db.lock(), id).is_ok())
        })
        .collect();
    let wins = handles.into_iter().filter_map(|h| h.join().ok()).filter(|ok| *ok).count();
    assert_eq!(wins, 1);
    assert_eq!(owned(&db.lock()), vec!["first_break"]);
}

#[test]
fn active_days_use_the_fixed_offset_across_midnight() {
    let times = [
        "2026-06-01T01:00:00+00:00",
        "2026-06-01T15:59:00+00:00",
        "2026-06-01T16:00:00+00:00",
    ];
    assert_eq!(facts_from(times, 480), Facts { confirmed: 3, active_days: 2 });
    assert_eq!(facts_from(times, 0), Facts { confirmed: 3, active_days: 1 });

    let db = database();
    db.execute("UPDATE meta SET value='480' WHERE key=?1", [OFFSET_KEY]).unwrap();
    schema::migrate(&db).unwrap();
    assert_eq!(offset(&db).unwrap(), 480);
}

#[test]
fn several_unlocks_arrive_together_and_rewards_toggle() {
    let db = database();
    assert!(set_enabled(&db, "first_break", false).is_err());
    for day in 1..=4 {
        db.execute(
            "INSERT INTO reminder_log(fired_at,action) VALUES(?1,'acked')",
            [format!("2026-01-0{day}T12:00:00+00:00")],
        )
        .unwrap();
    }
    let id = shown(&db);
    let (_, added) = confirm_and_unlock(&db, id).unwrap();
    assert_eq!(added, vec!["first_break", "five_breaks", "three_days"]);
    set_enabled(&db, "five_breaks", false).unwrap();
    let view = views(&db).unwrap().into_iter().find(|v| v.id == "five_breaks").unwrap();
    assert!(!view.enabled && view.unlocked_at.is_some());
    assert_eq!((view.current, view.target), (5, 5));
}

#[test]
fn restore_replaces_instead_of_merging() {
    let db = legacy(5);
    schema::migrate(&db).unwrap();
    let saved = snapshot(&db).unwrap();
    restore(&db, Some(&saved)).unwrap();
    restore(&db, Some(&saved)).unwrap();
    assert_eq!(snapshot(&db).unwrap(), saved);

    restore(&db, None).unwrap();
    let recomputed = snapshot(&db).unwrap();
    restore(&db, None).unwrap();
    assert_eq!(snapshot(&db).unwrap(), recomputed);
    assert_eq!(recomputed.unlocks.len(), 3);

    db.execute("DELETE FROM reminder_log", []).unwrap();
    restore(&db, None).unwrap();
    assert!(owned(&db).is_empty());
    assert!(validate(&saved, std::iter::empty()).is_err());
}

#[test]
fn opening_a_legacy_file_keeps_a_pre_migration_copy() {
    let dir = std::env::temp_dir().join(format!(
        "pet3d-ach-{}-{}",
        std::process::id(),
        Utc::now().timestamp_micros()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("task.db");
    {
        let db = Connection::open(&path).unwrap();
        schema::migrate(&db).unwrap();
        db.execute_batch(
            "DROP TABLE achievement_unlocks;
             UPDATE meta SET value='2' WHERE key='schema_version';
             INSERT INTO reminder_log(fired_at,action) VALUES('2026-01-01T00:00:00+00:00','acked');",
        )
        .unwrap();
    }
    let db = task_repo::open_db(path.to_str().unwrap()).unwrap();
    assert_eq!(owned(&db), vec!["first_break"]);
    drop(db);
    let copy = Connection::open(dir.join("task.before-v3.db")).unwrap();
    let version: String = copy
        .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, "2");
    drop(copy);
    let _ = std::fs::remove_dir_all(dir);
}
