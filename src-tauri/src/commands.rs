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
    state.backup.shutdown();
    state.config.flush_now();
    app.exit(0);
}

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> Settings {
    state.config.get()
}

#[tauri::command]
pub fn settings_set(app: AppHandle, state: State<AppState>, mut patch: Value) -> Result<Settings, String> {
    // The active character only changes through a committed switch or a restore.
    if let Some(map) = patch.as_object_mut() {
        map.remove("activeCharacterId");
    }
    let prev = state.config.get();
    let next = state.config.patch(patch)?;
    state.config.persist()?;

    // 提醒开关/间隔变化
    if next.reminder.enabled != prev.reminder.enabled
        || next.reminder.interval_minutes != prev.reminder.interval_minutes
    {
        if next.reminder.enabled {
            state.reminder.start(next.reminder.interval_minutes);
            state.reminder.apply_work_hours(&next.reminder.work_hours);
        } else {
            state.reminder.stop();
        }
        let _ = crate::reminder::publish(&app, &state.reminder_status());
    } else if next.reminder.work_hours != prev.reminder.work_hours
        || next.reminder.follow_up_notice != prev.reminder.follow_up_notice
    {
        if next.reminder.enabled {
            state.reminder.apply_work_hours(&next.reminder.work_hours);
        }
        if !next.reminder.follow_up_notice {
            state.reminder.cancel_follow_up();
        }
        let _ = crate::reminder::publish(&app, &state.reminder_status());
    }

    if next.system.auto_start != prev.system.auto_start {
        crate::autostart::set(&app, next.system.auto_start)?;
    }

    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_always_on_top(next.pet.always_on_top);
        let (base_w, base_h) = windows::PET_SIZE;
        let w = base_w * next.pet.scale;
        let h = base_h * next.pet.scale;
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(w, h)));
        if next.pet.scale != prev.pet.scale {
            crate::pet_place::after_scale(&app);
        }
    }

    if next.pet.scale != prev.pet.scale
        || next.pet.opacity != prev.pet.opacity
        || next.pet.personality != prev.pet.personality
        || next.pet.flirty_dialogue != prev.pet.flirty_dialogue
    {
        let _ = crate::characters::sync_active_prefs(&state.paths.data_dir, &next);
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
    state.reminder_status()
}

#[tauri::command]
pub fn reminder_start(app: AppHandle, state: State<AppState>, interval_minutes: u32) -> Result<(), String> {
    state.reminder.start(interval_minutes);
    state
        .reminder
        .apply_work_hours(&state.config.get().reminder.work_hours);
    state.config.patch(serde_json::json!({
        "reminder": { "enabled": true, "intervalMinutes": interval_minutes }
    }))?;
    state.config.flush_now();
    let _ = crate::reminder::publish(&app, &state.reminder_status());
    Ok(())
}

#[tauri::command]
pub fn reminder_stop(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.reminder.stop();
    state
        .config
        .patch(serde_json::json!({ "reminder": { "enabled": false } }))?;
    state.config.flush_now();
    let _ = crate::reminder::publish(&app, &state.reminder_status());
    Ok(())
}

#[tauri::command]
pub fn reminder_snooze(app: AppHandle, minutes: u32) -> Result<(), String> {
    windows::close_masks_with_action(&app, "snoozed", Some(minutes.clamp(1,180)))
}

#[tauri::command]
pub fn reminder_reset(app: AppHandle, state: State<AppState>) {
    state.reminder.reset();
    let _ = crate::reminder::publish(&app, &state.reminder_status());
}

#[tauri::command]
pub async fn mask_show(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let _gate = state.break_gate.try_lock().ok_or("正在处理提醒，请稍后再试")?;
    if state.mask_session.lock().is_some() {
        return Err("已经在休息中".into());
    }
    let settings = state.config.get();
    windows::show_masks(&app, settings.reminder.duration_seconds, settings.lock.mask_all_displays, true)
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
pub fn pet_save_position(
    app: AppHandle,
    x: i32,
    y: i32,
) -> Result<crate::config::PetPosition, String> {
    crate::pet_place::save_user_position(&app, x, y)
}

#[tauri::command]
pub fn pet_set_scale(app: AppHandle, state: State<AppState>, scale: f64) -> Result<(), String> {
    state.config.set_scale(scale);
    let next = state.config.get();
    let _ = crate::characters::sync_active_prefs(&state.paths.data_dir, &next);
    crate::pet_place::after_scale(&app);
    let _ = app.emit_to("panel", "settings://changed", &next);
    Ok(())
}

#[tauri::command]
pub fn pet_list_monitors(app: AppHandle) -> Vec<crate::pet_place::MonitorView> {
    crate::pet_place::list_monitors(&app)
}

#[tauri::command]
pub fn pet_place_on_monitor(
    app: AppHandle,
    monitor_id: Option<String>,
    reset: bool,
) -> Result<crate::config::PetPosition, String> {
    crate::pet_place::place_on_monitor(&app, monitor_id.as_deref(), reset)
}

#[tauri::command]
pub fn pet_recover(app: AppHandle) -> Result<(), String> {
    crate::pet_health::recover(&app)
}

// Creating a WebView2 window inside a synchronous command deadlocks on Windows.
#[tauri::command]
pub async fn panel_show(app: AppHandle) -> Result<(), String> {
    windows::show_panel(&app)
}
