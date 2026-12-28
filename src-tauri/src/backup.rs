mod archive;
#[cfg(test)]
mod tests;
use crate::{commands, state::AppState};
use std::{fs, io::Write, path::PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

fn save(state: &AppState, db: &rusqlite::Connection, kind: &str) -> Result<String, String> {
    let dir = PathBuf::from(&state.paths.data_dir).join("backups");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!(
        "{}-{}.json",
        kind,
        chrono::Local::now().format("%Y%m%d-%H%M%S-%f")
    );
    let path = dir.join(name);
    let bytes = archive::encode(db, state.config.get())?;
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create_new(&temp).map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(temp, &path).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn backup_export(state: State<AppState>) -> Result<String, String> {
    save(&state, &state.db.lock(), "pet3d")
}

#[tauri::command]
pub fn backup_folder(state: State<AppState>) -> Result<(), String> {
    let dir = PathBuf::from(&state.paths.data_dir).join("backups");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn backup_restore(
    app: AppHandle,
    state: State<AppState>,
    raw: String,
) -> Result<String, String> {
    if app.webview_windows().keys().any(|k| k.starts_with("mask-")) {
        return Err("请在休息遮罩关闭后恢复".into());
    }
    let archive = archive::decode(&raw)?;
    let path = {
        let db = state.db.lock();
        let path = save(&state, &db, "before-restore")?;
        archive::replace(&db, &archive).map_err(|e| format!("恢复失败，原数据已保留：{e}"))?;
        path
    };
    // Machine-specific paths, position and startup registration belong to this PC.
    let mut settings = archive.settings;
    settings.pet.position = state.config.get().pet.position;
    settings.reminder.snooze_minutes = settings.reminder.snooze_minutes.clamp(1, 180);
    let patch =
        serde_json::json!({"reminder":settings.reminder,"pet":settings.pet,"lock":settings.lock});
    let _ = app.emit(
        "task://changed",
        serde_json::json!({"reason":"restore_backup"}),
    );
    let _ = app.emit("progress://restored", ());
    commands::settings_set(app, state, patch)
        .map_err(|e| format!("数据已恢复，设置未完全应用：{e}。原备份：{path}"))?;
    Ok(path)
}
