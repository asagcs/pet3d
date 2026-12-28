mod activity;
pub(crate) mod fullscreen;
mod schedule;
mod tasks;
#[cfg(test)]
mod tests;
use crate::config::ConfigStore;
use crate::db::task_repo;
use crate::state::AppState;
use chrono::{Local, TimeZone};
use parking_lot::Mutex;
use schedule::{Event, Schedule};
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
    pub away: bool,
    pub fullscreen: bool,
    pub quiet_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderFiredPayload {
    pub at: i64,
    pub duration_seconds: u32,
    pub mask: bool,
}

pub struct ReminderEngine(Mutex<Schedule>);

impl ReminderEngine {
    pub fn new() -> Self {
        Self(Mutex::default())
    }

    pub fn status(&self, cfg: &ConfigStore) -> ReminderStatus {
        let s = cfg.get().reminder;
        let timer = self.0.lock();
        ReminderStatus {
            enabled: s.enabled,
            interval_minutes: s.interval_minutes,
            next_at: timer.next.map(|at| {
                chrono::Utc::now().timestamp()
                    + at.saturating_duration_since(Instant::now()).as_secs() as i64
            }),
            running: timer.next.is_some(),
            away: timer.away,
            fullscreen: timer.fullscreen,
            quiet_until: timer.quiet_until,
        }
    }

    pub fn start(&self, minutes: u32) {
        self.0.lock().configure(minutes, Instant::now());
    }
    pub fn stop(&self) {
        *self.0.lock() = Schedule::default();
    }
    pub fn reset(&self) {
        self.0.lock().restart(Instant::now());
    }
    pub fn snooze(&self, minutes: u32) {
        self.0.lock().snooze(minutes, Instant::now());
    }
}

#[tauri::command]
pub fn reminder_quiet(app: AppHandle, preset: &str) -> Result<(), String> {
    let now = Local::now();
    let until = match preset {
        "resume" => None,
        "30m" => Some(now.timestamp() + 1800),
        "1h" => Some(now.timestamp() + 3600),
        "tomorrow" => {
            let midnight = now
                .date_naive()
                .succ_opt()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .ok_or("无法确定明天的日期")?;
            Some(
                Local
                    .from_local_datetime(&midnight)
                    .earliest()
                    .ok_or("无法确定本地时间")?
                    .timestamp(),
            )
        }
        _ => return Err("未知的免打扰时长".into()),
    };
    let state = app.state::<AppState>();
    state.reminder.0.lock().quiet(until, Instant::now());
    publish(&app, &state.reminder.status(&state.config)).map_err(|err| err.to_string())
}

pub fn publish(app: &AppHandle, status: &ReminderStatus) -> tauri::Result<()> {
    crate::tray::sync_reminder(app, status);
    app.emit("reminder://state", status)
}

pub fn spawn_loop(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let state = app.state::<AppState>();
        state.config.maybe_flush();
        if state.mask_session.lock().is_some() {
            continue;
        }
        let settings = state.config.get();
        let idle = if settings.reminder.enabled && settings.reminder.detect_idle {
            activity::idle_seconds()
        } else {
            Some(0)
        };
        let at = chrono::Utc::now().timestamp();
        let full = settings.reminder.quiet_fullscreen && fullscreen::active();
        let event = {
            let mut schedule = state.reminder.0.lock();
            let now = Instant::now();
            schedule.set_fullscreen(full, now);
            schedule.poll(now, at, idle, settings.reminder.advance_notice)
        };
        match event {
            Event::Notice => {
                let _ = app.emit("reminder://notice", ());
            }
            Event::Due => deliver(&app, &state, &settings, at),
            Event::None => {}
        }
        let status = state.reminder.status(&state.config);
        let _ = publish(&app, &status);
        if !full
            && !status.away
            && status.quiet_until.is_none()
            && !app
                .webview_windows()
                .keys()
                .any(|label| label.starts_with("mask-"))
        {
            if let Err(e) = tasks::deliver(&app, &state) {
                log::warn!("待办提醒失败: {}", e);
            }
        }
    });
}

fn deliver(app: &AppHandle, state: &AppState, settings: &crate::config::Settings, at: i64) {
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
            app,
            settings.reminder.duration_seconds,
            settings.lock.mask_all_displays,
        ) {
            log::error!("创建遮罩失败: {}", e);
        }
    }
}
