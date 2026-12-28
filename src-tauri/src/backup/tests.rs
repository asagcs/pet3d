use super::archive::*;
use crate::{
    config::Settings,
    db::{schema, task_repo as repo, task_time},
};
use rusqlite::Connection;

fn example() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    schema::migrate(&db).unwrap();
    repo::create(
        &db,
        "散步".into(),
        Some("test".into()),
        Some(2),
        Some("2026-01-02T10:00".into()),
        "daily".into(),
    )
    .unwrap();
    repo::log_reminder(&db, "acked", None).unwrap();
    db.execute("UPDATE tasks SET notified=1", []).unwrap();
    db
}
fn snapshot(db: &Connection) -> String {
    String::from_utf8(encode(db, Settings::default()).unwrap()).unwrap()
}
#[test]
fn roundtrip_keeps_recurrence_notifications_and_points() {
    let db = example();
    let raw = snapshot(&db);
    repo::soft_delete(&db, 1).unwrap();
    replace(&db, &decode(&raw).unwrap()).unwrap();
    assert_eq!(snapshot(&db), raw);
    assert!(task_time::due_tasks(&db, "2099-01-01T00:00")
        .unwrap()
        .is_empty());
}

#[test]
fn invalid_or_duplicate_records_cannot_partially_replace_data() {
    let db = example();
    let raw = snapshot(&db);
    assert!(decode(&raw.replace("pet3d-v1", "pet3d-v2")).is_err());
    assert!(decode(&raw.replace("daily", "broken")).is_err());
    let mut value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let duplicate = value["tasks"][0].clone();
    value["tasks"].as_array_mut().unwrap().push(duplicate);
    assert!(replace(&db, &decode(&value.to_string()).unwrap()).is_err());
    assert_eq!(snapshot(&db), raw);
}

#[test]
fn damaged_settings_are_preserved_before_reset() {
    let dir = std::env::temp_dir().join(format!(
        "pet3d-test-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(&path, "{broken").unwrap();
    let store = crate::config::ConfigStore::load(path.clone()).unwrap();
    assert_eq!(store.get().reminder.interval_minutes, 40);
    let backup = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p != &path)
        .unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{broken");
    std::fs::remove_file(backup).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
