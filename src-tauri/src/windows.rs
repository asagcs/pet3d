use crate::db::task_repo;
use crate::state::AppState;
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MaskTick {
    remain_seconds: u32,
}

pub fn show_panel(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("panel") {
        w.show().map_err(|e| format!("WIN_SHOW: {}", e))?;
        w.set_focus().map_err(|e| format!("WIN_FOCUS: {}", e))?;
        return Ok(());
    }
    let win = WebviewWindowBuilder::new(
        app,
        "panel",
        WebviewUrl::App("index.html?win=panel".into()),
    )
    .title("待办与设置")
    .inner_size(420.0, 640.0)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| format!("WIN_CREATE: 无法创建面板 - {}", e))?;
    win.show().ok();
    win.set_focus().ok();
    Ok(())
}

pub fn show_settings_panel(app: &AppHandle) -> Result<(), String> {
    show_panel(app)?;
    let _ = app.emit(
        "tray://action",
        serde_json::json!({ "action": "open_settings" }),
    );
    Ok(())
}

pub fn toggle_pet(app: &AppHandle) -> Result<(), String> {
    let Some(pet) = app.get_webview_window("pet") else {
        return Err("WIN_MISSING: 桌宠窗口不存在".into());
    };
    if pet.is_visible().unwrap_or(false) {
        pet.hide().map_err(|e| format!("WIN_HIDE: {}", e))?;
    } else {
        pet.show().map_err(|e| format!("WIN_SHOW: {}", e))?;
    }
    Ok(())
}

pub fn hide_pet(app: &AppHandle) {
    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.hide();
    }
}

pub fn show_pet(app: &AppHandle) {
    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.show();
    }
}

pub fn show_masks(
    app: &AppHandle,
    duration_seconds: u32,
    all_displays: bool,
) -> Result<(), String> {
    close_masks(app);
    hide_pet(app);

    let monitors = if all_displays {
        app.available_monitors()
            .map_err(|e| format!("MONITOR: {}", e))?
    } else {
        vec![app
            .primary_monitor()
            .map_err(|e| format!("MONITOR: {}", e))?
            .ok_or_else(|| "MONITOR: 找不到主显示器".to_string())?]
    };

    for (i, mon) in monitors.iter().enumerate() {
        let label = format!("mask-{}", i);
        let size = mon.size();
        let pos = mon.position();
        let scale = mon.scale_factor();
        let w = size.width as f64 / scale;
        let h = size.height as f64 / scale;
        let x = pos.x as f64 / scale;
        let y = pos.y as f64 / scale;

        let win = WebviewWindowBuilder::new(
            app,
            &label,
            WebviewUrl::App("index.html?win=mask".into()),
        )
        .title("强制休息遮罩")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(w, h)
        .position(x, y)
        .visible(true)
        .focused(true)
        .build()
        .map_err(|e| format!("WIN_CREATE: 遮罩窗口失败 - {}", e))?;

        let app2 = app.clone();
        let label2 = label.clone();
        win.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = app2.state::<AppState>();
                if !*state.mask_allow_close.lock() {
                    api.prevent_close();
                    log::info!("遮罩 CloseRequested 已拦截 ({})", label2);
                }
            }
        });
    }

    *app.state::<AppState>().mask_allow_close.lock() = false;
    spawn_mask_timer(app.clone(), duration_seconds);
    Ok(())
}

fn spawn_mask_timer(app: AppHandle, duration_seconds: u32) {
    std::thread::spawn(move || {
        let total = duration_seconds.max(1);
        for remain in (0..=total).rev() {
            let _ = app.emit("mask://tick", MaskTick { remain_seconds: remain });
            if remain == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
            let any = app
                .webview_windows()
                .keys()
                .any(|k| k.starts_with("mask-"));
            if !any {
                return;
            }
        }
        let _ = close_masks_with_action(&app, "completed");
    });
}

pub fn close_masks(app: &AppHandle) {
    let _ = close_masks_with_action(app, "skipped");
}

pub fn close_masks_with_action(app: &AppHandle, action: &str) -> Result<(), String> {
    *app.state::<AppState>().mask_allow_close.lock() = true;
    let labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|k| k.starts_with("mask-"))
        .cloned()
        .collect();
    for label in labels {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.close();
        }
    }
    show_pet(app);
    let _ = app.emit("mask://closed", serde_json::json!({ "action": action }));
    {
        let state = app.state::<AppState>();
        let db = state.db.lock();
        let _ = task_repo::log_reminder(&db, action, None);
    }
    app.state::<AppState>().reminder.reset();
    Ok(())
}

pub fn place_pet_default(app: &AppHandle) {
    let Some(pet) = app.get_webview_window("pet") else {
        return;
    };
    let state = app.state::<AppState>();
    let settings = state.config.get();
    if let (Some(x), Some(y)) = (settings.pet.position.x, settings.pet.position.y) {
        let _ = pet.set_position(tauri::Position::Logical(LogicalPosition::new(
            x as f64, y as f64,
        )));
        if position_on_any_monitor(app, x, y) {
            let pet_w = 300.0 * settings.pet.scale;
            let pet_h = 360.0 * settings.pet.scale;
            let _ = pet.set_size(tauri::Size::Logical(LogicalSize::new(pet_w, pet_h)));
            return;
        }
    }
    if let Ok(Some(mon)) = app.primary_monitor() {
        let size = mon.size();
        let pos = mon.position();
        let scale = mon.scale_factor();
        let mw = size.width as f64 / scale;
        let mh = size.height as f64 / scale;
        let mx = pos.x as f64 / scale;
        let my = pos.y as f64 / scale;
        let pet_w = 300.0 * settings.pet.scale;
        let pet_h = 360.0 * settings.pet.scale;
        let x = mx + mw - pet_w - 24.0;
        let y = my + mh - pet_h - 24.0;
        let _ = pet.set_position(tauri::Position::Logical(LogicalPosition::new(x, y)));
        let _ = pet.set_size(tauri::Size::Logical(LogicalSize::new(pet_w, pet_h)));
    }
}

fn position_on_any_monitor(app: &AppHandle, x: i32, y: i32) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return true;
    };
    for mon in monitors {
        let size = mon.size();
        let pos = mon.position();
        let scale = mon.scale_factor();
        let left = (pos.x as f64 / scale) as i32;
        let top = (pos.y as f64 / scale) as i32;
        let right = left + (size.width as f64 / scale) as i32;
        let bottom = top + (size.height as f64 / scale) as i32;
        if x >= left - 50 && x < right && y >= top - 50 && y < bottom {
            return true;
        }
    }
    false
}
