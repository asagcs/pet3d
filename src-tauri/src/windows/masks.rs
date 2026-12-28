use super::{hide_pet, show_pet};
use crate::{db::task_repo, state::AppState};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MaskTick {
    remain_seconds: u32,
}

pub fn show_masks(
    app: &AppHandle,
    duration_seconds: u32,
    all_displays: bool,
    manual: bool,
) -> Result<(), String> {
    if app
        .webview_windows()
        .keys()
        .any(|key| key.starts_with("mask-"))
    {
        return Err("休息遮罩已打开".into());
    }
    let tip = chrono::Utc::now().timestamp().rem_euclid(5);
    let visible = app
        .get_webview_window("pet")
        .is_some_and(|w| w.is_visible().unwrap_or(false));

    let monitors = if all_displays {
        app.available_monitors()
            .map_err(|e| format!("MONITOR: {}", e))?
    } else {
        vec![app
            .primary_monitor()
            .map_err(|e| format!("MONITOR: {}", e))?
            .ok_or_else(|| "MONITOR: 找不到主显示器".to_string())?]
    };

    if monitors.is_empty() {
        return Err("未找到显示器".into());
    }
    for (i, mon) in monitors.iter().enumerate() {
        let label = format!("mask-{}", i);
        let size = mon.size();
        let pos = mon.position();

        let win = WebviewWindowBuilder::new(
            app,
            &label,
            WebviewUrl::App(format!("index.html?win=mask&tip={tip}&manual={manual}").into()),
        )
        .title("强制休息遮罩")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(size.width as f64, size.height as f64)
        .position(pos.x as f64, pos.y as f64)
        .visible(false)
        .focused(true)
        .build()
        .map_err(|e| {
            for (name, window) in app.webview_windows() {
                if name.starts_with("mask-") {
                    let _ = window.destroy();
                }
            }
            format!("WIN_CREATE: 遮罩窗口失败 - {}", e)
        })?;
        // Mixed-DPI desktops keep a single physical virtual space; apply bounds after creation.
        let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
            pos.x, pos.y,
        )));
        let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
            size.width,
            size.height,
        )));
        let _ = win.show();

        let app2 = app.clone();
        let label2 = label.clone();
        win.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = app2.state::<AppState>();
                if state.mask_session.lock().is_some() {
                    api.prevent_close();
                    log::info!("遮罩 CloseRequested 已拦截 ({})", label2);
                }
            }
        });
    }

    let session = std::time::Instant::now();
    *app.state::<AppState>().mask_session.lock() = Some((session, visible));
    if visible {
        hide_pet(app);
    }
    if manual {
        if let Err(err) = task_repo::log_reminder(&app.state::<AppState>().db.lock(), "shown", None) {
            log::warn!("记录主动休息失败: {err}");
        }
    }
    let state = app.state::<AppState>();
    let _ = crate::reminder::publish(app, &state.reminder_status());
    spawn_mask_timer(app.clone(), duration_seconds, session);
    Ok(())
}

fn spawn_mask_timer(app: AppHandle, duration_seconds: u32, session: std::time::Instant) {
    std::thread::spawn(move || {
        let total = duration_seconds.max(1);
        loop {
            if !app
                .state::<AppState>()
                .mask_session
                .lock()
                .is_some_and(|(id, _)| id == session)
            {
                return;
            }
            let remain = (total as u64).saturating_sub(session.elapsed().as_secs()) as u32;
            let _ = app.emit(
                "mask://tick",
                MaskTick {
                    remain_seconds: remain,
                },
            );
            if remain == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let _ = finish(&app, "completed", Some(session), None);
    });
}

pub fn close_masks_with_action(
    app: &AppHandle,
    action: &str,
    minutes: Option<u32>,
) -> Result<(), String> {
    finish(app, action, None, minutes)
}

fn finish(
    app: &AppHandle,
    action: &str,
    expected: Option<std::time::Instant>,
    minutes: Option<u32>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    // Only the first monitor or timer to claim this session can log an outcome.
    // Never block the UI thread while a worker is creating native windows.
    let gate = if expected.is_some() {
        state.break_gate.lock()
    } else {
        state.break_gate.try_lock().ok_or("休息窗口正在加载，请稍后再试")?
    };
    let Some(restore) = claim(&mut state.mask_session.lock(), expected) else {
        return Ok(());
    };
    if let Some(minutes) = minutes {
        state.reminder.snooze(minutes);
    } else {
        state.reminder.reset();
    }
    drop(gate);
    for (name, window) in app.webview_windows() {
        if name.starts_with("mask-") {
            let _ = window.close();
        }
    }
    if restore {
        show_pet(app);
    }
    if let Err(err) =
        task_repo::log_reminder(&state.db.lock(), action, minutes.map(|n| i64::from(n) * 60))
    {
        log::warn!("记录休息结果失败: {err}");
    }
    let _ = app.emit("mask://closed", serde_json::json!({"action":action}));
    let _ = crate::reminder::publish(app, &state.reminder_status());
    Ok(())
}

fn claim(
    active: &mut Option<(std::time::Instant, bool)>,
    expected: Option<std::time::Instant>,
) -> Option<bool> {
    let (id, visible) = (*active)?;
    if expected.is_some_and(|old| old != id) {
        return None;
    }
    *active = None;
    Some(visible)
}

#[test]
fn stale_timer_and_second_monitor_cannot_finish_twice() {
    let old = std::time::Instant::now();
    let mut active = Some((old + std::time::Duration::from_secs(1), false));
    assert_eq!(claim(&mut active, Some(old)), None);
    assert_eq!(claim(&mut active, None), Some(false));
    assert_eq!(claim(&mut active, None), None);
}
