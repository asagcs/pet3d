use crate::{db::task_time, state::AppState};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

pub fn deliver(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let now = chrono::Local::now().format(task_time::FORMAT).to_string();
    let tasks = task_time::due_tasks(&state.db.lock(), &now).map_err(|e| e.to_string())?;
    let Some(first) = tasks.first() else {
        return Ok(());
    };
    let body = if tasks.len() == 1 {
        first.title.clone()
    } else {
        format!("{} 等 {} 项待办已到时间", first.title, tasks.len())
    };
    app.notification()
        .builder()
        .title("桌宠 · 待办提醒")
        .body(&body)
        .show()
        .map_err(|e| e.to_string())?;
    let _ = app.emit_to("pet", "task://due", &body);
    task_time::mark_sent(&state.db.lock(), &tasks).map_err(|e| e.to_string())
}
