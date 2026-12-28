mod reminder;
use crate::db::task_repo;
use crate::state::AppState;
use crate::windows;
pub use reminder::sync as sync_reminder;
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
    let recover = MenuItem::with_id(
        app,
        "recover_pet",
        "找回桌宠",
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let tasks = MenuItem::with_id(
        app,
        "tasks",
        &format!("待办清单 ({})", pending),
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let summary = MenuItem::with_id(
        app,
        "reminder_summary",
        "正在读取久坐提醒…",
        false,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let toggle = MenuItem::with_id(app, "toggle_reminder", "切换久坐提醒", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quiet = tauri::menu::Submenu::new(app, "免打扰", true).map_err(|e| e.to_string())?;
    for (id, text) in [
        ("30m", "30 分钟"),
        ("1h", "1 小时"),
        ("tomorrow", "直到明天"),
        ("resume", "结束免打扰"),
    ] {
        let item =
            MenuItem::with_id(app, id, text, true, None::<&str>).map_err(|e| e.to_string())?;
        quiet.append(&item).map_err(|e| e.to_string())?;
    }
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
    let quit =
        MenuItem::with_id(app, "quit", "退出", true, None::<&str>).map_err(|e| e.to_string())?;
    let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;

    let menu = Menu::with_items(
        app,
        &[
            &summary, &toggle, &quiet, &sep, &show_pet, &recover, &tasks, &settings, &autostart,
            &sep, &quit,
        ],
    )
    .map_err(|e| e.to_string())?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "TRAY: 缺少默认图标".to_string())?;

    let click_times = std::sync::Arc::new(std::sync::Mutex::new(Vec::<std::time::Instant>::new()));
    let click_times2 = click_times.clone();

    let icon = TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("桌宠")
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

    app.manage(reminder::Controls {
        summary,
        toggle,
        quiet,
        icon,
        tasks,
        last: Default::default(),
    });
    let state = app.state::<AppState>();
    sync_reminder(app, &state.reminder_status());
    Ok(())
}

fn handle_menu(app: &AppHandle, id: &str) {
    match id {
        "recover_pet" => {
            if let Err(err) = crate::pet_health::recover(app) {
                log::warn!("恢复桌宠失败: {err}");
            }
        }
        "toggle_pet" => {
            let _ = windows::toggle_pet(app);
        }
        "tasks" => {
            let _ = windows::show_panel(app);
        }
        "toggle_reminder" => {
            let state = app.state::<AppState>();
            let enabled = !state.config.get().reminder.enabled;
            let patch = serde_json::json!({ "reminder": { "enabled": enabled } });
            if let Err(err) = crate::commands::settings_set(app.clone(), state, patch) {
                log::warn!("切换提醒失败: {}", err);
            }
        }
        "30m" | "1h" | "tomorrow" | "resume" => {
            if let Err(err) = crate::reminder::reminder_quiet(app.clone(), id) {
                log::warn!("免打扰设置失败: {}", err);
            }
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
            app.state::<AppState>().backup.shutdown();
            app.state::<AppState>().config.flush_now();
            app.exit(0);
        }
        _ => {
            log::info!("托盘菜单: {}", id);
        }
    }
}

pub fn refresh_task_label(app: &AppHandle) {
    if let (Some(controls), Some(state)) = (app.try_state::<reminder::Controls>(), app.try_state::<AppState>()) {
        let pending = task_repo::pending_count(&state.db.lock());
        let _ = controls.tasks.set_text(format!("待办清单 ({pending})"));
    }
    let _ = app.emit(
        "tray://action",
        serde_json::json!({ "action": "refresh_badge" }),
    );
}
