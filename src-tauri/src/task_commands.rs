use crate::db::task_repo::{self, Task, TaskFilter, TaskPatch};
use crate::state::AppState;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub fn task_create(
    app: AppHandle,
    state: State<AppState>,
    title: String,
    note: Option<String>,
    priority: Option<i32>,
    due_at: Option<String>,
    recurrence: Option<String>,
) -> Result<Task, String> {
    let task = {
        let db = state.db.lock();
        task_repo::create(
            &db,
            title,
            note,
            priority,
            due_at,
            recurrence.unwrap_or_else(|| "none".into()),
        )?
    };
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "create" }));
    crate::tray::refresh_task_label(&app);
    Ok(task)
}

#[tauri::command]
pub fn task_list(state: State<AppState>, filter: TaskFilter) -> Result<Vec<Task>, String> {
    let db = state.db.lock();
    task_repo::list(&db, filter)
}

#[tauri::command]
pub fn task_update(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
    patch: TaskPatch,
) -> Result<Task, String> {
    let task = {
        let db = state.db.lock();
        task_repo::update(&db, id, patch)?
    };
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "update" }));
    Ok(task)
}

#[tauri::command]
pub fn task_set_status(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
    status: i32,
) -> Result<Task, String> {
    let task = {
        let db = state.db.lock();
        task_repo::set_status(&db, id, status)?
    };
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "status" }));
    if status == 1 {
        let _ = app.emit("pet://reaction", serde_json::json!({ "kind": "finish" }));
    }
    crate::tray::refresh_task_label(&app);
    Ok(task)
}

#[tauri::command]
pub fn task_delete(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    {
        let db = state.db.lock();
        task_repo::soft_delete(&db, id)?;
    }
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "delete" }));
    crate::tray::refresh_task_label(&app);
    Ok(())
}

#[tauri::command]
pub fn task_restore(app: AppHandle, state: State<AppState>, id: i64) -> Result<Task, String> {
    let task = {
        let db = state.db.lock();
        task_repo::restore(&db, id)?
    };
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "restore" }));
    crate::tray::refresh_task_label(&app);
    Ok(task)
}

#[tauri::command]
pub fn task_reorder(
    app: AppHandle,
    state: State<AppState>,
    ordered_ids: Vec<i64>,
) -> Result<(), String> {
    {
        let db = state.db.lock();
        task_repo::reorder(&db, &ordered_ids)?;
    }
    let _ = app.emit("task://changed", serde_json::json!({ "reason": "reorder" }));
    Ok(())
}
