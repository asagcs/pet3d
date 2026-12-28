#[cfg(windows)]
pub fn idle_seconds() -> Option<u32> {
    use windows_sys::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut input = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: input is writable for the call. Both counters wrap every ~49.7 days.
    unsafe {
        if GetLastInputInfo(&mut input) == 0 {
            return None;
        }
        Some(GetTickCount().wrapping_sub(input.dwTime) / 1000)
    }
}

#[cfg(not(windows))]
pub fn idle_seconds() -> Option<u32> {
    None
}
