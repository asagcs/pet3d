use super::*;
fn database() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    crate::db::schema::migrate(&db).unwrap();
    db
}
fn log(db: &Connection, action: &str) -> i64 {
    task_repo::log_reminder(db, action, None).unwrap();
    db.last_insert_rowid()
}

#[test]
fn timeout_is_not_confirmation_and_each_reminder_scores_once() {
    let db = database();
    let id = log(&db, "shown");
    log(&db, "completed");
    let before = report(&db, Utc::now()).unwrap();
    assert_eq!(before.points, 0);
    assert_eq!(before.pending_id, Some(id));
    assert_eq!(confirm(&db, id).unwrap(), 1);
    assert!(confirm(&db, id).is_err());
    let after = report(&db, Utc::now()).unwrap();
    let today = after.days.last().unwrap();
    assert_eq!((today.shown, today.completed, today.confirmed), (1, 1, 1));
    assert_eq!(after.points, 1);
}

#[test]
fn stale_skipped_snoozed_and_expired_reminders_do_not_score() {
    let db = database();
    for action in ["skipped", "snoozed"] {
        let id = log(&db, "shown");
        log(&db, action);
        assert!(confirm(&db, id).is_err());
    }
    let old = log(&db, "shown");
    log(&db, "shown");
    assert!(confirm(&db, old).is_err());
    assert_eq!(
        pending(&db, Utc::now() + chrono::Duration::minutes(31)).unwrap(),
        None
    );
}

#[test]
fn local_calendar_counts_completed_tasks_and_keeps_lifetime_points() {
    let db = database();
    db.execute(
        "INSERT INTO reminder_log(fired_at,action) VALUES('2000-01-01','acked')",
        [],
    )
    .unwrap();
    let task = task_repo::create(&db, "test".into(), None, None, None, "none".into()).unwrap();
    task_repo::set_status(&db, task.id, 1).unwrap();
    let data = report(&db, Utc::now()).unwrap();
    assert_eq!(data.days.len(), 35);
    assert_eq!(data.points, 1);
    assert_eq!(data.days.last().unwrap().tasks, 1);
    assert_eq!(data.days.iter().map(|d| d.confirmed).sum::<u32>(), 0);
    task_repo::set_status(&db, task.id, 0).unwrap();
    assert_eq!(
        report(&db, Utc::now()).unwrap().days.last().unwrap().tasks,
        0
    );
}
