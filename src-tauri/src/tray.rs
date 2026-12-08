use crate::db::task_repo;
use crate::state::AppState;
use crate::windows;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

pub fn setup(app: &AppHandle) -> Result<(), String> {
    let pending = {
        let state = app.state::<AppState>();
        let count = task_repo::pending_count(&state.db.lock());
        count
    };

    let show_pet = MenuItem::with_id(app, "toggle_pet", "显示/隐藏桌宠", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let tasks = MenuItem::with_id(
        app,
        "tasks",
        &format!("待办清单 ({})", pending),
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let pause = MenuItem::with_id(app, "toggle_reminder", "暂停提醒", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let autostart_enabled = crate::autostart::get(app).unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "开机自启",
        true,
        autostart_enabled,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>).map_err(|e| e.to_string())?;
    let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    let menu = Menu::with_items(
        app,
        &[&show_pet, &tasks, &pause, &sep, &settings, &autostart, &sep, &quit],
    )
    .map_err(|e| e.to_string())?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "TRAY: 缺少默认图标".to_string())?;

    let click_times = std::sync::Arc::new(std::sync::Mutex::new(Vec::<std::time::Instant>::new()));
    let click_times2 = click_times.clone();

    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("3D桌宠")
        .on_menu_event(|app, event| {
            handle_menu(app, event.id.as_ref());
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let now = std::time::Instant::now();
                let mut times = click_times2.lock().unwrap();
                times.retain(|t| now.duration_since(*t).as_millis() < 400);
                times.push(now);
                if times.len() >= 2 {
                    times.clear();
                    let _ = windows::show_panel(app);
                } else {
                    let _ = windows::toggle_pet(app);
                }
            }
        })
        .build(app)
        .map_err(|e| format!("TRAY: {}", e))?;

    Ok(())
}

fn handle_menu(app: &AppHandle, id: &str) {
    match id {
        "toggle_pet" => {
            let _ = windows::toggle_pet(app);
        }
        "tasks" => {
            let _ = windows::show_panel(app);
        }
        "toggle_reminder" => {
            let state = app.state::<AppState>();
            let st = state.reminder.status(&state.config);
            if st.running {
                state.reminder.stop();
                let _ = state.config.patch(serde_json::json!({
                    "reminder": { "enabled": false }
                }));
            } else {
                let mins = state.config.get().reminder.interval_minutes;
                state.reminder.start(mins);
                let _ = state.config.patch(serde_json::json!({
                    "reminder": { "enabled": true }
                }));
            }
            let _ = app.emit(
                "reminder://state",
                state.reminder.status(&state.config),
            );
        }
        "settings" => {
            let _ = windows::show_settings_panel(app);
        }
        "autostart" => {
            let cur = crate::autostart::get(app).unwrap_or(false);
            let next = !cur;
            if let Err(e) = crate::autostart::set(app, next) {
                log::error!("{}", e);
            } else {
                let _ = app.state::<AppState>().config.patch(serde_json::json!({
                    "system": { "autoStart": next }
                }));
            }
        }
        "quit" => {
            app.state::<AppState>().config.flush_now();
            app.exit(0);
        }
        _ => {
            log::info!("托盘菜单: {}", id);
        }
    }
}

pub fn refresh_task_label(app: &AppHandle) {
    let _ = app.emit(
        "tray://action",
        serde_json::json!({ "action": "refresh_badge" }),
    );
}
