use crate::reminder::ReminderStatus;
use parking_lot::Mutex;
use tauri::{
    menu::{MenuItem, Submenu},
    tray::TrayIcon,
    AppHandle, Manager, Wry,
};

pub(super) struct Controls {
    pub summary: MenuItem<Wry>,
    pub toggle: MenuItem<Wry>,
    pub quiet: Submenu<Wry>,
    pub icon: TrayIcon<Wry>,
    pub tasks: MenuItem<Wry>,
    pub last: Mutex<String>,
}

fn summary(s: &ReminderStatus) -> String {
    let detail = if s.resting {
        format!("{} · 休息中", if s.enabled { "已开启" } else { "已关闭" })
    } else if !s.enabled {
        "已关闭".into()
    } else if s.pause_reason.as_deref() == Some("quiet") || s.quiet_until.is_some() {
        let time = s
            .quiet_until
            .and_then(|until| chrono::DateTime::from_timestamp(until, 0))
            .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
            .unwrap_or_default();
        format!("已开启 · 免打扰至 {time}")
    } else if s.pause_reason.as_deref() == Some("lunch") {
        let time = s
            .next_boundary
            .and_then(|until| chrono::DateTime::from_timestamp(until, 0))
            .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
            .unwrap_or_default();
        format!("已开启 · 午休至 {time}")
    } else if s.pause_reason.as_deref() == Some("offHours") {
        "已开启 · 非工作时段".into()
    } else if s.fullscreen {
        "已开启 · 全屏暂停".into()
    } else if s.away {
        "已开启 · 离席暂停".into()
    } else if !s.running {
        "已开启 · 计时暂停".into()
    } else {
        format!("已开启 · 每 {} 分钟", s.interval_minutes)
    };
    format!("久坐提醒：{detail}")
}

pub fn sync(app: &AppHandle, status: &ReminderStatus) {
    let Some(controls) = app.try_state::<Controls>() else {
        return;
    };
    let label = summary(status);
    {
        let mut last = controls.last.lock();
        if *last == label {
            return;
        }
        *last = label.clone();
    }
    let action = if status.enabled {
        "关闭久坐提醒"
    } else {
        "开启久坐提醒"
    };
    let _ = controls.summary.set_text(&label);
    let _ = controls.toggle.set_text(action);
    let _ = controls.quiet.set_enabled(status.enabled);
    let _ = controls.icon.set_tooltip(Some(format!("桌宠 · {label}")));
}

#[test]
fn paused_and_disabled_are_distinct() {
    let mut s = ReminderStatus {
        enabled: true,
        running: true,
        resting: false,
        interval_minutes: 40,
        next_at: Some(123),
        quiet_until: None,
        fullscreen: false,
        away: false,
        pause_reason: None,
        next_boundary: None,
    };
    assert_eq!(summary(&s), "久坐提醒：已开启 · 每 40 分钟");
    s.running = false;
    s.away = true;
    assert!(summary(&s).contains("离席暂停"));
    s.fullscreen = true;
    assert!(summary(&s).contains("全屏暂停"));
    s.quiet_until = Some(123);
    assert!(summary(&s).contains("免打扰至"));
    s.enabled = false;
    assert_eq!(summary(&s), "久坐提醒：已关闭");
}
