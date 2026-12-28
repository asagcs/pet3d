use crate::state::AppState;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

const POLL: Duration = Duration::from_secs(3);
const TIMEOUT: Duration = Duration::from_secs(12);
const RETRY: Duration = Duration::from_secs(60);
const MAX_RETRY: Duration = Duration::from_secs(15 * 60);
const STABLE: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Health {
    started: bool,
    last_frame: Option<Instant>,
    last_reload: Option<Instant>,
    failures: u32,
    healthy_since: Option<Instant>,
}

fn backoff(failures: u32) -> Duration {
    RETRY
        .saturating_mul(1 << failures.saturating_sub(1).min(4))
        .min(MAX_RETRY)
}

impl Health {
    pub fn ready(&mut self) -> bool {
        let first = !self.started;
        self.started = true;
        self.last_frame = None;
        self.healthy_since = None;
        first
    }

    fn frame(&mut self, now: Instant) {
        self.last_frame = Some(now);
        let since = *self.healthy_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= STABLE {
            self.failures = 0;
        }
    }

    fn reloaded(&mut self, now: Instant) {
        self.last_reload = Some(now);
        self.last_frame = None;
        self.healthy_since = None;
        self.failures = self.failures.saturating_add(1);
    }

    fn needs_reload(&mut self, now: Instant, visible: bool) -> bool {
        if !self.started || !visible {
            self.last_frame = None;
            self.healthy_since = None;
            return false;
        }
        let last = *self.last_frame.get_or_insert(now);
        let stalled = now.saturating_duration_since(last) >= TIMEOUT;
        if stalled {
            self.healthy_since = None;
        }
        stalled
            && self
                .last_reload
                .is_none_or(|t| now.saturating_duration_since(t) >= backoff(self.failures))
    }
}

#[tauri::command]
pub fn frame_ok(state: State<AppState>) {
    state.pet_health.lock().frame(Instant::now());
}

fn reload(app: &AppHandle, pet: &tauri::WebviewWindow) -> Result<(), String> {
    let state = app.state::<AppState>();
    state.pet_health.lock().reloaded(Instant::now());
    *state.force_cursor.write() = None;
    pet.reload().map_err(|e| e.to_string())
}

pub fn recover(app: &AppHandle) -> Result<(), String> {
    if app.state::<AppState>().mask_session.lock().is_some() {
        return Ok(());
    }
    let pet = app.get_webview_window("pet").ok_or("桌宠窗口不存在")?;
    if pet.is_minimized().unwrap_or(false) {
        let _ = pet.unminimize();
    }
    crate::pet_place::recover_to_primary(app)?;
    app.state::<AppState>().pet_health.lock().failures = 0;
    reload(app, &pet)
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL);
        let Some(pet) = app.get_webview_window("pet") else {
            continue;
        };
        let state = app.state::<AppState>();
        let visible = pet.is_visible().unwrap_or(false)
            && !pet.is_minimized().unwrap_or(true)
            && state.mask_session.lock().is_none();
        let _ = pet.emit("pet://visibility", visible);
        // Background tabs and exclusive fullscreen can legitimately stop animation frames.
        let check = visible && !crate::reminder::fullscreen::active();
        let stalled = state.pet_health.lock().needs_reload(Instant::now(), check);
        if !check {
            continue;
        }
        if state.config.get().pet.always_on_top && matches!(pet.is_always_on_top(), Ok(false)) {
            let _ = pet.set_always_on_top(true);
        }
        if stalled {
            let attempt = state.pet_health.lock().failures + 1;
            log::warn!(
                "桌宠连续 12 秒没有有效画面，重新加载桌宠窗口（第 {attempt} 次，下次至少间隔 {} 秒）",
                backoff(attempt).as_secs()
            );
            if let Err(e) = reload(&app, &pet) {
                log::warn!("恢复桌宠失败: {e}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_time_and_first_load_do_not_trigger_reloads() {
        let mut h = Health::default();
        let now = Instant::now();
        assert!(!h.needs_reload(now, true));
        assert!(h.ready());
        assert!(!h.needs_reload(now, true));
        assert!(!h.needs_reload(now + TIMEOUT, false));
        assert!(!h.needs_reload(now + TIMEOUT * 3, true));
        assert!(h.needs_reload(now + TIMEOUT * 4, true));
        h.last_reload = Some(now + TIMEOUT * 4);
        assert!(!h.ready());
        assert!(!h.needs_reload(now + TIMEOUT * 5, true));
        assert!(!h.needs_reload(now + TIMEOUT * 6, true));
        assert!(h.needs_reload(now + TIMEOUT * 10, true));
    }

    #[test]
    fn repeated_failures_back_off_until_frames_are_stable() {
        let mut h = Health::default();
        let now = Instant::now();
        h.ready();
        h.reloaded(now);
        h.reloaded(now);
        assert!(!h.needs_reload(now, true));
        assert!(!h.needs_reload(now + RETRY, true));
        assert!(h.needs_reload(now + RETRY * 2, true));
        assert_eq!(backoff(50), MAX_RETRY);
        h.frame(now);
        h.frame(now + STABLE);
        assert_eq!(h.failures, 0);
    }
}
