use crate::config::Settings;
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
    // A renderer reload must not move the pet or undo a deliberate hide.
    if !state.pet_health.lock().ready() {
        return Ok(());
    }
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
    state.config.persist()?;

    // 提醒开关/间隔变化
    if next.reminder.enabled != prev.reminder.enabled
        || next.reminder.interval_minutes != prev.reminder.interval_minutes
    {
        if next.reminder.enabled {
            state.reminder.start(next.reminder.interval_minutes);
        } else {
            state.reminder.stop();
        }
        let _ = crate::reminder::publish(&app, &state.reminder.status(&state.config));
    }

    if next.system.auto_start != prev.system.auto_start {
        crate::autostart::set(&app, next.system.auto_start)?;
    }

    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_always_on_top(next.pet.always_on_top);
        let (base_w, base_h) = windows::pet_base_size(&next.pet.render_mode);
        let w = base_w * next.pet.scale;
        let h = base_h * next.pet.scale;
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)));
        // 切换 2D/3D 尺寸变化且未手动固定位置时，重新贴合右下角工作区（任务栏上方）
        if next.pet.render_mode != prev.pet.render_mode
            && next.pet.position.x.is_none()
            && next.pet.position.y.is_none()
        {
            windows::place_pet_default(&app);
        }
    }

    let _ = app.emit("settings://changed", &next);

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
    let _ = crate::reminder::publish(&app, &state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn reminder_stop(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.reminder.stop();
    state
        .config
        .patch(serde_json::json!({ "reminder": { "enabled": false } }))?;
    state.config.flush_now();
    let _ = crate::reminder::publish(&app, &state.reminder.status(&state.config));
    Ok(())
}

#[tauri::command]
pub fn reminder_snooze(app: AppHandle, minutes: u32) -> Result<(), String> {
    windows::close_masks_with_action(&app, "snoozed", Some(minutes.clamp(1,180)))
}

#[tauri::command]
pub fn reminder_reset(app: AppHandle, state: State<AppState>) {
    state.reminder.reset();
    let _ = crate::reminder::publish(&app, &state.reminder.status(&state.config));
}

#[tauri::command]
pub fn mask_show(app: AppHandle, state: State<AppState>, duration_seconds: u32) -> Result<(), String> {
    let all = state.config.get().lock.mask_all_displays;
    windows::show_masks(&app, duration_seconds, all)
}

#[tauri::command]
pub fn mask_close_all(app: AppHandle) -> Result<(), String> {
    windows::close_masks_with_action(&app, "skipped", None)
}

#[tauri::command]
pub fn pet_set_hit_area(state: State<AppState>, cx: f64, cy: f64, r: f64) {
    *state.hit_area.write() = HitArea { cx, cy, r };
}

#[tauri::command]
pub fn pet_set_ignore_cursor(
    app: AppHandle,
    state: State<AppState>,
    ignore: Option<bool>,
) -> Result<(), String> {
    *state.force_cursor.write() = ignore;
    if let Some(flag) = ignore {
        if let Some(pet) = app.get_webview_window("pet") {
            pet.set_ignore_cursor_events(flag)
                .map_err(|e| format!("CURSOR: {}", e))?;
        }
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
    let render_mode = state.config.get().pet.render_mode;
    if let Some(pet) = app.get_webview_window("pet") {
        let s = scale.clamp(0.6, 1.6);
        let (base_w, base_h) = windows::pet_base_size(&render_mode);
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            base_w * s,
            base_h * s,
        )));
    }
    Ok(())
}

#[tauri::command]
pub fn panel_show(app: AppHandle) -> Result<(), String> {
    windows::show_panel(&app)
}
