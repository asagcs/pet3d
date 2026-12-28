use super::*;
use crate::db::{schema, task_repo as repo};

#[test]
fn calendar() {
    let now = parse("2026-12-25T10:00").unwrap();
    assert_eq!(
        next("2026-12-25T09:00", "weekdays", now).unwrap(),
        "2026-12-28T09:00"
    );
    assert_eq!(
        next("2026-12-01T09:00", "weekly", now).unwrap(),
        "2026-12-29T09:00"
    );
    assert_eq!(
        next("2026-12-01T11:00", "daily", now).unwrap(),
        "2026-12-25T11:00"
    );
    assert!(validate(None, "daily").is_err());
    assert!(validate(Some("2026-12-26T10:00"), "weekdays").is_err());
}

#[test]
fn repeat_and_clear() {
    let db = Connection::open_in_memory().unwrap();
    schema::migrate(&db).unwrap();
    let task = repo::create(
        &db,
        "test".into(),
        None,
        None,
        Some("2099-01-01T09:00".into()),
        "daily".into(),
    )
    .unwrap();
    schema::migrate(&db).unwrap();
    for status in [1, 1, 0, 1] {
        repo::set_status(&db, task.id, status).unwrap();
    }
    let due = due_tasks(&db, "2099-01-02T09:00").unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(
        repo::get_by_id(&db, due[0].id).unwrap().due_at.as_deref(),
        Some("2099-01-02T09:00")
    );
    let patch = serde_json::from_str(r#"{"dueAt":null,"recurrence":"none"}"#).unwrap();
    repo::update(&db, due[0].id, patch).unwrap();
    assert!(due_tasks(&db, "2099-01-03T00:00").unwrap().is_empty());
}

#[test]
fn migration_retains_existing_tasks_and_rescheduling_rearms_notifications() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);
        INSERT INTO meta VALUES('schema_version','1');
        CREATE TABLE tasks(id INTEGER PRIMARY KEY,title TEXT,note TEXT,status INTEGER,
          priority INTEGER,due_at TEXT,sort_order INTEGER,created_at TEXT,updated_at TEXT,
          completed_at TEXT,deleted_at TEXT);
        INSERT INTO tasks VALUES(7,'old','note',0,2,'2026-12-01T09:00',4,'a','b',NULL,NULL);",
    )
    .unwrap();
    schema::migrate(&db).unwrap();
    let old = repo::get_by_id(&db, 7).unwrap();
    assert_eq!(old.recurrence, "none");
    assert_eq!(old.note, "note");
    let now = "2026-12-01T10:00";
    let batch = due_tasks(&db, now).unwrap();
    assert_eq!(batch.len(), 1);
    mark_sent(&db, &batch).unwrap();
    schema::migrate(&db).unwrap();
    assert!(due_tasks(&db, now).unwrap().is_empty());
    repo::update(
        &db,
        7,
        serde_json::from_str(r#"{"dueAt":"2026-12-01T09:30"}"#).unwrap(),
    )
    .unwrap();
    mark_sent(&db, &batch).unwrap();
    assert_eq!(due_tasks(&db, now).unwrap().len(), 1);
    repo::soft_delete(&db, 7).unwrap();
    assert!(due_tasks(&db, now).unwrap().is_empty());
}
