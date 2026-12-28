#[cfg(windows)]
pub fn active() -> bool {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{
            ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL,
        },
        UI::WindowsAndMessaging::{
            GetClassNameW, GetClientRect, GetForegroundWindow, GetShellWindow,
            GetWindowThreadProcessId,
        },
    };
    // SAFETY: handles are borrowed. All output buffers live through each call.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() || window == GetShellWindow() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == std::process::id() {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        if matches!(
            String::from_utf16_lossy(&class[..len as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd"
        ) {
            return false;
        }

        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut origin = POINT::default();
        let mut rect = RECT::default();
        if monitor.is_null()
            || GetMonitorInfoW(monitor, &mut info) == 0
            || GetClientRect(window, &mut rect) == 0
            || ClientToScreen(window, &mut origin) == 0
        {
            return false;
        }
        // Client bounds exclude title bars and resize borders of maximized windows.
        let m = info.rcMonitor;
        covers(
            [
                origin.x,
                origin.y,
                origin.x + rect.right,
                origin.y + rect.bottom,
            ],
            [m.left, m.top, m.right, m.bottom],
        )
    }
}

#[cfg(not(windows))]
pub fn active() -> bool {
    false
}

#[cfg(any(windows, test))]
fn covers(client: [i32; 4], monitor: [i32; 4]) -> bool {
    client[0] <= monitor[0]
        && client[1] <= monitor[1]
        && client[2] >= monitor[2]
        && client[3] >= monitor[3]
}

#[test]
fn handles_secondary_monitor_and_taskbar() {
    let screen = [-1920, 0, 0, 1080];
    assert!(covers(screen, screen));
    assert!(!covers([-1920, 0, 0, 1040], screen));
    assert!(!covers([-1920, 30, 0, 1080], screen));
}
