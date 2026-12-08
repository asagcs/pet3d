use crate::config::ConfigStore;
use crate::db::task_repo;
use crate::state::AppState;
use parking_lot::Mutex;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderStatus {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub next_at: Option<i64>,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderFiredPayload {
    pub at: i64,
    pub duration_seconds: u32,
    pub mask: bool,
}

pub struct ReminderEngine {
    running: Mutex<bool>,
    next_at: Mutex<Option<Instant>>,
    interval: Mutex<Duration>,
    last_tick_wall: Mutex<Instant>,
}

impl ReminderEngine {
    pub fn new() -> Self {
        Self {
            running: Mutex::new(false),
            next_at: Mutex::new(None),
            interval: Mutex::new(Duration::from_secs(40 * 60)),
            last_tick_wall: Mutex::new(Instant::now()),
        }
    }

    pub fn status(&self, cfg: &ConfigStore) -> ReminderStatus {
        let s = cfg.get();
        let next = self.next_at.lock().map(|at| {
            let remain = at.saturating_duration_since(Instant::now()).as_secs() as i64;
            chrono::Utc::now().timestamp() + remain
        });
        ReminderStatus {
            enabled: s.reminder.enabled,
            interval_minutes: s.reminder.interval_minutes,
            next_at: next,
            running: *self.running.lock(),
        }
    }

    pub fn start(&self, interval_minutes: u32) {
        let mins = interval_minutes.clamp(5, 180);
        *self.interval.lock() = Duration::from_secs(mins as u64 * 60);
        *self.running.lock() = true;
        *self.next_at.lock() = Some(Instant::now() + *self.interval.lock());
        *self.last_tick_wall.lock() = Instant::now();
        log::info!("提醒计时启动: {} 分钟", mins);
    }

    pub fn stop(&self) {
        *self.running.lock() = false;
        *self.next_at.lock() = None;
        log::info!("提醒计时已暂停");
    }

    pub fn reset(&self) {
        if *self.running.lock() {
            *self.next_at.lock() = Some(Instant::now() + *self.interval.lock());
        }
    }

    pub fn snooze(&self, minutes: u32) {
        *self.running.lock() = true;
        *self.next_at.lock() = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
    }

    #[allow(dead_code)]
    pub fn sync_from_settings(&self, cfg: &ConfigStore) {
        let s = cfg.get();
        *self.interval.lock() = Duration::from_secs(s.reminder.interval_minutes as u64 * 60);
        if s.reminder.enabled {
            if !*self.running.lock() {
                self.start(s.reminder.interval_minutes);
            } else {
                // 保持 running，仅更新 interval；下次到点后用新间隔
            }
        } else {
            self.stop();
        }
    }

    fn check_due(&self) -> bool {
        if !*self.running.lock() {
            return false;
        }
        // 睡眠唤醒：墙钟跳跃过大则立即触发一次
        let mut last = self.last_tick_wall.lock();
        let wall_delta = last.elapsed();
        *last = Instant::now();
        if wall_delta > Duration::from_secs(30) {
            if let Some(next) = *self.next_at.lock() {
                if Instant::now() >= next || wall_delta > *self.interval.lock() {
                    return true;
                }
            }
        }
        match *self.next_at.lock() {
            Some(at) if Instant::now() >= at => true,
            _ => false,
        }
    }
}

pub fn spawn_loop(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let state = app.state::<AppState>();
            state.config.maybe_flush();

            if !state.reminder.check_due() {
                let st = state.reminder.status(&state.config);
                let _ = app.emit("reminder://state", &st);
                continue;
            }

            // 触发
            let settings = state.config.get();
            let at = chrono::Utc::now().timestamp();
            let payload = ReminderFiredPayload {
                at,
                duration_seconds: settings.reminder.duration_seconds,
                mask: settings.lock.mask_on_remind,
            };
            log::info!("提醒触发 mask={}", payload.mask);

            {
                let db = state.db.lock();
                let _ = task_repo::log_reminder(&db, "shown", None);
            }

            let _ = app.emit("reminder://fired", &payload);

            if settings.reminder.system_notify {
                let _ = app
                    .notification()
                    .builder()
                    .title("3D桌宠 · 休息提醒")
                    .body("已经坐了好久啦，起来动一动吧")
                    .show();
            }

            if settings.lock.mask_on_remind {
                if let Err(e) = crate::windows::show_masks(
                    &app,
                    settings.reminder.duration_seconds,
                    settings.lock.mask_all_displays,
                ) {
                    log::error!("创建遮罩失败: {}", e);
                }
            }

            // 重置周期，避免补发风暴
            state.reminder.reset();
            let st = state.reminder.status(&state.config);
            let _ = app.emit("reminder://state", &st);
        }
    });
}
