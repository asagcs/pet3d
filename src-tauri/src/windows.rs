mod masks;
use crate::state::AppState;
pub use masks::{close_masks_with_action, show_masks};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder,
};

pub fn show_panel(app: &AppHandle) -> Result<(), String> {
    open_panel(app, false)
}

fn open_panel(app: &AppHandle, settings: bool) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("panel") {
        if w.is_minimized().unwrap_or(false) {
            let _ = w.unminimize();
        }
        w.show().map_err(|e| format!("WIN_SHOW: {}", e))?;
        w.set_focus().map_err(|e| format!("WIN_FOCUS: {}", e))?;
        if settings {
            let _ = w.emit(
                "tray://action",
                serde_json::json!({"action":"open_settings"}),
            );
        }
        return Ok(());
    }
    let url = if settings {
        "index.html?win=panel&tab=settings"
    } else {
        "index.html?win=panel"
    };
    let win = WebviewWindowBuilder::new(app, "panel", WebviewUrl::App(url.into()))
        .title("待办与设置")
        .inner_size(440.0, 680.0)
        .min_inner_size(370.0, 460.0)
        .resizable(true)
        .center()
        .build()
        .map_err(|e| format!("WIN_CREATE: 无法创建面板 - {}", e))?;
    win.show().ok();
    win.set_focus().ok();
    Ok(())
}

pub fn show_settings_panel(app: &AppHandle) -> Result<(), String> {
    open_panel(app, true)
}

pub fn toggle_pet(app: &AppHandle) -> Result<(), String> {
    let Some(pet) = app.get_webview_window("pet") else {
        return Err("WIN_MISSING: 桌宠窗口不存在".into());
    };
    if pet.is_visible().unwrap_or(false) {
        pet.hide().map_err(|e| format!("WIN_HIDE: {}", e))?;
    } else {
        show_pet(app);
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
        let top = app.state::<AppState>().config.get().pet.always_on_top;
        let _ = pet.set_always_on_top(top);
        let _ = pet.show();
        let _ = pet.emit("pet://visibility",true);
    }
}

pub const PET_3D_WIDTH: f64 = 136.0;
pub const PET_3D_HEIGHT: f64 = 160.0;
pub const PET_2D_WIDTH: f64 = 210.0;
pub const PET_2D_HEIGHT: f64 = 260.0;

pub fn pet_base_size(render_mode: &str) -> (f64, f64) {
    if render_mode == "3d" {
        (PET_3D_WIDTH, PET_3D_HEIGHT)
    } else {
        (PET_2D_WIDTH, PET_2D_HEIGHT)
    }
}

pub fn place_pet_default(app: &AppHandle) {
    let Some(pet) = app.get_webview_window("pet") else {
        return;
    };
    let state = app.state::<AppState>();
    let settings = state.config.get();
    let (base_w, base_h) = pet_base_size(&settings.pet.render_mode);
    let pet_w = base_w * settings.pet.scale;
    let pet_h = base_h * settings.pet.scale;
    let _ = pet.set_size(tauri::Size::Logical(LogicalSize::new(pet_w, pet_h)));

    if let (Some(x), Some(y)) = (settings.pet.position.x, settings.pet.position.y) {
        if position_on_any_monitor(app, x, y) {
            let _ = pet.set_position(tauri::Position::Logical(LogicalPosition::new(
                x as f64, y as f64,
            )));
            return;
        }
    }
    if let Ok(Some(mon)) = app.primary_monitor() {
        let work = mon.work_area();
        let scale = mon.scale_factor();
        let mw = work.size.width as f64 / scale;
        let mh = work.size.height as f64 / scale;
        let mx = work.position.x as f64 / scale;
        let my = work.position.y as f64 / scale;
        // 停靠在工作区右下角（任务栏上方），避免遮挡系统状态栏
        let x = mx + mw - pet_w - 16.0;
        let y = my + mh - pet_h - 12.0;
        let _ = pet.set_position(tauri::Position::Logical(LogicalPosition::new(x, y)));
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
