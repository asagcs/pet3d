use super::archive::{self, Archive};
use super::store;
use crate::characters;
use crate::config::ConfigStore;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
struct Marker {
    snapshot: String,
}

pub fn marker_path(data_dir: &str) -> PathBuf {
    PathBuf::from(data_dir).join("restore-pending.json")
}

pub fn capture(db: &Connection, config: &ConfigStore, data_dir: &str) -> Result<Archive, String> {
    let _library = characters::LIBRARY.lock();
    archive::capture(db, config.get(), characters::export_backup(data_dir))
}

/// Apply settings and character preferences. Machine registration and screen anchors stay local.
pub fn apply_settings(archive: &Archive, config: &Arc<ConfigStore>, data_dir: &str) -> Result<(), String> {
    let mut settings = archive.settings.clone();
    settings.pet.position = config.get().pet.position;
    settings.reminder.snooze_minutes = settings.reminder.snooze_minutes.clamp(1, 180);
    let active = if archive.characters.is_empty() {
        characters::BUILTIN_ID.to_string()
    } else {
        settings.active_character_id.clone()
    };
    config.patch(serde_json::json!({
        "reminder": settings.reminder,
        "pet": settings.pet,
        "lock": settings.lock,
        "activeCharacterId": active
    }))?;
    characters::restore_backup(data_dir, &archive.characters, config)?;
    config.persist()
}

fn roll_back(db: &Connection, config: &Arc<ConfigStore>, data_dir: &str, before: &Archive) -> Result<(), String> {
    archive::replace(db, before).map_err(|e| e.to_string())?;
    characters::drop_added(data_dir, &before.characters)?;
    apply_settings(before, config, data_dir)?;
    fs::remove_file(marker_path(data_dir)).map_err(|e| store::io_message(&e))
}

pub fn run(db: &Connection, config: &Arc<ConfigStore>, data_dir: &str, next: &Archive) -> Result<PathBuf, String> {
    run_with(db, config, data_dir, next, apply_settings)
}

pub fn run_with(
    db: &Connection,
    config: &Arc<ConfigStore>,
    data_dir: &str,
    next: &Archive,
    apply: impl FnOnce(&Archive, &Arc<ConfigStore>, &str) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let marker = marker_path(data_dir);
    if marker.exists() {
        return Err("上次恢复尚未完成，请重启桌宠后再试".into());
    }
    archive::preflight(next)?;
    let _library = characters::LIBRARY.lock();
    let mut before = capture(db, config, data_dir)?;
    let saved = store::save(data_dir, "before-restore", &mut before)
        .map_err(|e| format!("无法创建恢复前快照，原数据未改动：{e}"))?;
    let name = saved.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = serde_json::to_vec(&Marker { snapshot: name }).map_err(|e| e.to_string())?;
    store::write_atomic(&marker, &marker.with_extension("json.tmp"), &bytes)
        .map_err(|e| format!("无法开始恢复，原数据未改动：{}", store::io_message(&e)))?;

    let applied = archive::replace(db, next)
        .map_err(|e| e.to_string())
        .and_then(|_| apply(next, config, data_dir))
        .and_then(|_| fs::remove_file(&marker).map_err(|e| store::io_message(&e)));
    if let Err(err) = applied {
        return match roll_back(db, config, data_dir, &before) {
            Ok(()) => Err(format!("恢复失败，已回退到原数据：{err}")),
            Err(again) => Err(format!(
                "恢复失败（{err}），回退未完成（{again}）。重启桌宠会再次尝试回退。原备份：{}",
                saved.display()
            )),
        };
    }
    Ok(saved)
}

/// Finish an interrupted restore by returning to the snapshot taken before it.
pub fn recover(db: &Connection, config: &Arc<ConfigStore>, data_dir: &str) -> Result<bool, String> {
    let marker = marker_path(data_dir);
    let raw = match fs::read(&marker) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(store::io_message(&e)),
    };
    let parsed: Marker = serde_json::from_slice(&raw).map_err(|_| "恢复标记损坏".to_string())?;
    let name = parsed.snapshot;
    if !name.starts_with("before-restore-") || name.contains(['/', '\\', ':']) {
        return Err("恢复标记无效".into());
    }
    let before = store::load(&store::dir(data_dir).join(name))?;
    roll_back(db, config, data_dir, &before)?;
    Ok(true)
}
