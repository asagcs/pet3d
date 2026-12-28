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
fn legacy_backups_recompute_achievements_and_empty_backups_open() {
    let db = example();
    let mut value: serde_json::Value = serde_json::from_str(&snapshot(&db)).unwrap();
    value.as_object_mut().unwrap().remove("achievements");
    let legacy = decode(&value.to_string()).unwrap();
    replace(&db, &legacy).unwrap();
    let once = snapshot(&db);
    replace(&db, &legacy).unwrap();
    assert_eq!(snapshot(&db), once);
    let restored = crate::achievements::snapshot(&db).unwrap();
    assert_eq!(restored.unlocks.len(), 1);
    assert_eq!(restored.unlocks[0].id, "first_break");

    let empty = Connection::open_in_memory().unwrap();
    schema::migrate(&empty).unwrap();
    replace(&db, &decode(&snapshot(&empty)).unwrap()).unwrap();
    assert!(crate::achievements::snapshot(&db).unwrap().unlocks.is_empty());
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

use super::{restore, store};
use crate::{characters, config::ConfigStore};
use std::{fs, io, path::PathBuf, sync::Arc};

struct Home {
    root: PathBuf,
    db: Connection,
    config: Arc<ConfigStore>,
}

impl Home {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "pet3d-backup-{name}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir_all(&root).unwrap();
        let config = ConfigStore::load(root.join("settings.json")).unwrap();
        characters::bootstrap(root.to_str().unwrap(), &config).unwrap();
        let db = repo::open_db(root.join("task.db").to_str().unwrap()).unwrap();
        repo::create(&db, "原任务".into(), None, None, None, "none".into()).unwrap();
        Self { root, db, config }
    }
    fn dir(&self) -> &str {
        self.root.to_str().unwrap()
    }
    fn capture(&self) -> Archive {
        restore::capture(&self.db, &self.config, self.dir()).unwrap()
    }
    fn state(&self) -> Vec<u8> {
        self.capture().to_bytes().unwrap()
    }
    fn other(&self) -> Archive {
        let mut value: serde_json::Value = serde_json::from_slice(&self.state()).unwrap();
        value["tasks"][0]["task"]["title"] = "新任务".into();
        value["settings"]["reminder"]["intervalMinutes"] = 75.into();
        value["settings"]["system"]["autoStart"] = true.into();
        value["settings"]["pet"]["position"]["x"] = 999.into();
        value["characters"].as_array_mut().unwrap().push(serde_json::json!({
            "id": "guest", "name": "旅人", "builtin": false, "modelEntry": "a.model3.json",
            "scale": 1.0, "opacity": 1.0, "personality": "", "flirtyDialogue": true
        }));
        value["settings"]["activeCharacterId"] = "guest".into();
        decode(&value.to_string()).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.db = Connection::open_in_memory().unwrap();
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn auto_snapshots_rotate_only_registered_files() {
    let home = Home::new("rotate");
    let folder = store::dir(home.dir());
    let manual = store::save(home.dir(), "manual", &mut home.capture()).unwrap();
    let upgrade = store::save(home.dir(), "before-upgrade", &mut home.capture()).unwrap();
    let stranger = folder.join("auto-stranger.json");
    fs::write(&stranger, "{}").unwrap();
    for day in 1..=10 {
        store::save_auto(home.dir(), &mut home.capture(), &format!("2026-01-{day:02}")).unwrap();
    }
    let entries = store::auto_entries(home.dir());
    assert_eq!(entries.len(), store::KEEP_AUTO);
    assert_eq!(entries[0].day, "2026-01-04");
    assert!(store::done_today(&entries, "2026-01-10"));
    assert!(!store::done_today(&entries, "2026-01-11"));
    assert!(manual.exists() && upgrade.exists() && stranger.exists());
    let loaded = store::load(&folder.join(&entries[6].file)).unwrap();
    let meta = loaded.meta.unwrap();
    assert_eq!(meta.kind, "auto");
    assert_eq!(meta.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), store::KEEP_AUTO + 4);
}

#[test]
fn failed_writes_keep_the_last_good_snapshot() {
    let home = Home::new("write");
    let good = store::save_auto(home.dir(), &mut home.capture(), "2026-01-01").unwrap();
    let folder = store::dir(home.dir());
    let archive = home.capture();
    let target = folder.join("auto-next.json");
    let full = store::commit_with(&target, &archive, |tmp, bytes| {
        fs::write(tmp, &bytes[..bytes.len() / 2])?;
        Err(io::Error::from(io::ErrorKind::StorageFull))
    });
    assert_eq!(full.unwrap_err(), "磁盘空间不足");
    let denied = store::commit_with(&target, &archive, |_, _| Err(io::ErrorKind::PermissionDenied.into()));
    assert!(denied.unwrap_err().contains("权限"));
    let torn = store::commit_with(&target, &archive, |tmp, bytes| fs::write(tmp, &bytes[..10]));
    assert!(torn.unwrap_err().contains("校验失败"));
    assert!(!target.exists());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    assert!(store::load(&good).is_ok());

    let blocked = Home::new("blocked");
    fs::write(store::dir(blocked.dir()), "not a folder").unwrap();
    let before = blocked.state();
    let err = restore::run(&blocked.db, &blocked.config, blocked.dir(), &blocked.other()).unwrap_err();
    assert!(err.contains("原数据未改动"));
    assert_eq!(blocked.state(), before);
}

#[test]
fn damaged_future_and_escaping_backups_are_rejected() {
    let home = Home::new("reject");
    let raw = String::from_utf8(home.state()).unwrap();
    assert!(decode(&raw[..raw.len() / 2]).err().unwrap().contains("不完整"));
    assert!(decode(&raw.replace("pet3d-v1", "pet3d-v9")).err().unwrap().contains("不受支持"));
    assert!(decode("{}").is_err());
    let mut value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    value["characters"][0]["modelEntry"] = "../../settings.json".into();
    assert!(decode(&value.to_string()).err().unwrap().contains("越界"));
    let mut value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    value["characters"][0]["id"] = "../outside".into();
    assert!(decode(&value.to_string()).is_err());
    let mut future = home.capture();
    future.stamp("manual");
    future.meta.as_mut().unwrap().db_schema = 99;
    assert!(decode(&String::from_utf8(future.to_bytes().unwrap()).unwrap()).is_err());
}

#[test]
fn restore_is_repeatable_and_keeps_machine_settings() {
    let home = Home::new("restore");
    let next = home.other();
    let saved = restore::run(&home.db, &home.config, home.dir(), &next).unwrap();
    assert!(store::load(&saved).is_ok());
    let settings = home.config.get();
    assert_eq!(settings.reminder.interval_minutes, 75);
    assert!(!settings.system.auto_start);
    assert_eq!(settings.pet.position.x, None);
    assert_eq!(settings.active_character_id, characters::BUILTIN_ID);
    let once = home.state();
    restore::run(&home.db, &home.config, home.dir(), &next).unwrap();
    assert_eq!(home.state(), once);
    assert!(!restore::marker_path(home.dir()).exists());

    let mut legacy: serde_json::Value = serde_json::from_slice(&home.state()).unwrap();
    let map = legacy.as_object_mut().unwrap();
    map.remove("characters");
    map.remove("achievements");
    legacy["settings"]["pet"]["scale"] = 1.3.into();
    restore::run(&home.db, &home.config, home.dir(), &decode(&legacy.to_string()).unwrap()).unwrap();
    assert_eq!(home.config.get().pet.scale, 1.3);
}

#[test]
fn settings_failure_and_interruption_roll_back() {
    let home = Home::new("rollback");
    home.config.persist().unwrap();
    let before = home.state();
    let next = home.other();
    let err = restore::run_with(&home.db, &home.config, home.dir(), &next, |archive, config, dir| {
        restore::apply_settings(archive, config, dir)?;
        Err("设置写入失败".into())
    })
    .unwrap_err();
    assert!(err.contains("已回退"));
    assert_eq!(home.state(), before);
    assert!(!restore::marker_path(home.dir()).exists());

    // Simulate a crash after the database was replaced.
    let saved = store::save(home.dir(), "before-restore", &mut home.capture()).unwrap();
    let name = saved.file_name().unwrap().to_str().unwrap();
    fs::write(restore::marker_path(home.dir()), format!("{{\"snapshot\":\"{name}\"}}")).unwrap();
    replace(&home.db, &next).unwrap();
    restore::apply_settings(&next, &home.config, home.dir()).unwrap();
    assert!(restore::run(&home.db, &home.config, home.dir(), &next).is_err());
    let reopened = ConfigStore::load(home.root.join("settings.json")).unwrap();
    assert!(restore::recover(&home.db, &reopened, home.dir()).unwrap());
    assert_eq!(restore::capture(&home.db, &reopened, home.dir()).unwrap().to_bytes().unwrap(), before);
    assert!(!restore::recover(&home.db, &reopened, home.dir()).unwrap());
}

#[test]
fn blank_data_is_skipped_and_retries_back_off() {
    let empty = Connection::open_in_memory().unwrap();
    schema::migrate(&empty).unwrap();
    assert!(capture(&empty, Settings::default(), Vec::new()).unwrap().is_blank());
    assert!(!capture(&example(), Settings::default(), Vec::new()).unwrap().is_blank());
    let coordinator = super::Coordinator::default();
    let guard = coordinator.lock().unwrap();
    assert!(coordinator.lock().is_err());
    drop(guard);
    assert!(coordinator.lock().is_ok());
    assert_eq!(super::retry_delay(1), super::RETRY);
    assert_eq!(super::retry_delay(20), super::MAX_RETRY);
}
