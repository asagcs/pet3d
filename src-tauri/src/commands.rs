use crate::config::Settings;
use crate::db::task_repo::{self, Task, TaskFilter, TaskPatch};
use crate::paths::AppPaths;
use crate::reminder::ReminderStatus;
use crate::state::{AppState, HitArea};
use crate::windows;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn app_paths(state: State<AppState>) -> AppPaths {
    state.paths.clone()
}

#[tauri::command]
pub fn pet_ready(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    windows::place_pet_default(&app);
    let settings = state.config.get();
    let autostart_flag = std::env::args().any(|a| a == "--autostart");
    if autostart_flag && settings.system.start_minimized {
        log::info!("自启最小化：仅托盘");
        return Ok(());
    }
    windows::show_pet(&app);
    Ok(())
}

#[tauri::command]
pub fn app_quit(app: AppHandle, state: State<AppState>) {
    state.config.flush_now();
    app.exit(0);
}

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> Settings {
    state.config.get()
}

#[tauri::command]
pub fn settings_set(app: AppHandle, state: State<AppState>, patch: Value) -> Result<Settings, String> {
    let prev = state.config.get();
    let next = state.config.patch(patch)?;
    state.config.flush_now();

    // 提醒开关/间隔变化
    if next.reminder.enabled != prev.reminder.enabled
        || next.reminder.interval_minutes != prev.reminder.interval_minutes
    {
        if next.reminder.enabled {
            state.reminder.start(next.reminder.interval_minutes);
        } else {
            state.reminder.stop();
        }
        let _ = app.emit("reminder://state", state.reminder.status(&state.config));
    }

    if next.system.auto_start != prev.system.auto_start {
        crate::autostart::set(&app, next.system.auto_start)?;
    }

    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_always_on_top(next.pet.always_on_top);
        let w = 300.0 * next.pet.scale;
        let h = 360.0 * next.pet.scale;
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)));
    }

    Ok(next)
}

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> Result<bool, String> {
    crate::autostart::get(&app)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, state: State<AppState>, enabled: bool) -> Result<(), String> {
    crate::autostart::set(&app, enabled)?;
    state
        .config
        .patch(serde_json::json!({ "system": { "autoStart": enabled } }))?;
    state.config.flush_now();
    Ok(())
}

#[tauri::command]
pub fn task_create(
    app: AppHandle,
    state: State<AppState>,
    title: String,
    note: Option<String>,
    priority: Option<i32>,
    due_at: Option<String>,
) -> Result<Task, String> {
    let task = {
        let db = state.db.lock();
        task_repo::create(&db, title, note, priority, due_at)?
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
    let _ = app.emit(
        "task://changed",
        serde_json::json!({ "reason": "status" }),
    );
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
    let _ = app.emit(
        "task://changed",
        serde_json::json!({ "reason": "reorder" }),
    );
    Ok(())
}

#[tauri::command]
pub fn reminder_status(state: State<AppState>) -> ReminderStatus {
    state.reminder.status(&state.config)
}

#[tauri::command]
pub fn reminder_start(app: AppHandle, state: State<AppState>, interval_minutes: u32) -> Result<(), String> {
    state.reminder.start(interval_minutes);
    state.config.patch(serde_json::json!({
        "reminder": { "enabled": true, "intervalMinutes": interval_minutes }
    }))?;
    state.config.flush_now();
    let _ = app.emit("reminder://state", state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn reminder_stop(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.reminder.stop();
    state
        .config
        .patch(serde_json::json!({ "reminder": { "enabled": false } }))?;
    state.config.flush_now();
    let _ = app.emit("reminder://state", state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn reminder_snooze(app: AppHandle, state: State<AppState>, minutes: u32) -> Result<(), String> {
    state.reminder.snooze(minutes);
    {
        let db = state.db.lock();
        let _ = task_repo::log_reminder(&db, "snoozed", Some(minutes as i64 * 60));
    }
    let _ = windows::close_masks_with_action(&app, "snoozed");
    let _ = app.emit("reminder://state", state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn reminder_reset(app: AppHandle, state: State<AppState>) {
    state.reminder.reset();
    let _ = app.emit("reminder://state", state.reminder.status(&state.config));
}

#[tauri::command]
pub fn reminder_ack(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    {
        let db = state.db.lock();
        let _ = task_repo::log_reminder(&db, "acked", None);
    }
    state.reminder.reset();
    let _ = app.emit("reminder://state", state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn mask_show(app: AppHandle, state: State<AppState>, duration_seconds: u32) -> Result<(), String> {
    let all = state.config.get().lock.mask_all_displays;
    windows::show_masks(&app, duration_seconds, all)
}

#[tauri::command]
pub fn mask_close_all(app: AppHandle) -> Result<(), String> {
    windows::close_masks_with_action(&app, "skipped")
}

#[tauri::command]
pub fn pet_set_hit_area(state: State<AppState>, cx: f64, cy: f64, r: f64) {
    *state.hit_area.write() = HitArea { cx, cy, r };
}

#[tauri::command]
pub fn pet_set_ignore_cursor(app: AppHandle, state: State<AppState>, ignore: bool) -> Result<(), String> {
    *state.force_cursor.write() = Some(ignore);
    if let Some(pet) = app.get_webview_window("pet") {
        pet.set_ignore_cursor_events(ignore)
            .map_err(|e| format!("CURSOR: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
pub fn pet_save_position(state: State<AppState>, x: i32, y: i32) {
    state.config.set_position(x, y);
}

#[tauri::command]
pub fn pet_set_scale(app: AppHandle, state: State<AppState>, scale: f64) -> Result<(), String> {
    state.config.set_scale(scale);
    if let Some(pet) = app.get_webview_window("pet") {
        let s = scale.clamp(0.6, 1.6);
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            300.0 * s,
            360.0 * s,
        )));
    }
    Ok(())
}

#[tauri::command]
pub fn panel_show(app: AppHandle) -> Result<(), String> {
    windows::show_panel(&app)
}
