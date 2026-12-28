#[cfg(windows)]
pub fn start(app: tauri::AppHandle) {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_F9,
        },
        WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
    };
    std::thread::spawn(move || {
        let hwnd = std::ptr::null_mut();
        // SAFETY: a null HWND registers the shortcut on this dedicated thread.
        if unsafe {
            RegisterHotKey(
                hwnd,
                1,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                VK_F9 as u32,
            )
        } == 0
        {
            log::warn!("Ctrl+Shift+F9 不可用: {}", std::io::Error::last_os_error());
            return;
        }
        let mut msg = MSG::default();
        // SAFETY: msg is writable, the thread owns this message queue.
        while unsafe { GetMessageW(&mut msg, hwnd, 0, 0) } > 0 {
            if msg.message != WM_HOTKEY || msg.wParam != 1 {
                continue;
            }
            if let Err(err) = open(&app) {
                log::warn!("无法打开待办: {err}");
            }
        }
        // SAFETY: release the hotkey on the registering thread.
        unsafe {
            UnregisterHotKey(hwnd, 1);
        }
    });
}

#[cfg(not(windows))]
pub fn start(_: tauri::AppHandle) {}

#[tauri::command]
pub async fn quick_task(app: tauri::AppHandle) -> Result<(), String> {
    open(&app)
}

fn open(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::{Emitter, Manager};
    if app
        .state::<crate::state::AppState>()
        .mask_session
        .lock()
        .is_some()
    {
        return Err("请先结束休息".into());
    }
    crate::windows::show_panel(app).map_err(|e| e.to_string())?;
    app.emit_to(
        "panel",
        "tray://action",
        serde_json::json!({"action":"quick_add"}),
    )
    .map_err(|e| e.to_string())
}
