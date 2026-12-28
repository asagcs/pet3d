mod masks;
use crate::state::AppState;
pub use masks::{close_masks_with_action, show_masks};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn show_panel(app: &AppHandle) -> Result<(), String> {
    open_panel(app, false)
}

static OPENING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

fn open_panel(app: &AppHandle, settings: bool) -> Result<(), String> {
    // Never wait here: a main-thread caller must not block on a worker creating the window.
    let Some(_opening) = OPENING.try_lock() else {
        return Ok(());
    };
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

pub const PET_SIZE: (f64, f64) = (210.0, 260.0);

pub fn place_pet_default(app: &AppHandle) {
    crate::pet_place::apply(app, crate::pet_place::PlaceIntent::Restore);
}
