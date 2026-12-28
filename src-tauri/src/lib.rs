mod autostart;
mod backup;
mod commands;
mod config;
mod db;
mod paths;
mod progress;
mod pet_health;
mod quick_add;
mod reminder;
mod state;
mod task_commands;
mod tray;
mod windows;

use config::ConfigStore;
use db::task_repo;
use paths::{log_file, resolve_paths};
use state::AppState;
use std::fs::OpenOptions;
use std::time::Duration;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = windows::show_panel(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .invoke_handler(tauri::generate_handler![
            backup::backup_export,
            backup::backup_restore,
            backup::backup_folder,
            commands::app_paths,
            commands::pet_ready,
            pet_health::frame_ok,
            commands::app_quit,
            commands::settings_get,
            commands::settings_set,
            commands::autostart_get,
            commands::autostart_set,
            task_commands::task_create,
            task_commands::task_list,
            task_commands::task_update,
            task_commands::task_set_status,
            task_commands::task_delete,
            task_commands::task_restore,
            task_commands::task_reorder,
            commands::reminder_status,
            reminder::reminder_quiet,
            commands::reminder_start,
            commands::reminder_stop,
            commands::reminder_snooze,
            commands::reminder_reset,
            progress::reminder_ack,
            progress::progress_report,
            commands::mask_show,
            commands::mask_close_all,
            commands::pet_set_hit_area,
            commands::pet_set_ignore_cursor,
            commands::pet_save_position,
            commands::pet_set_scale,
            commands::panel_show,
        ])
        .setup(|app| {
            let paths = resolve_paths();
            init_logger(&paths.data_dir);
            log::info!("启动 3D桌宠");
            log::info!(
                "路径 exe={} data={} fallback={}",
                paths.exe_dir,
                paths.data_dir,
                paths.fallback
            );

            let config = ConfigStore::load(std::path::PathBuf::from(&paths.settings_path))?;
            let db = task_repo::open_db(&paths.db_path)?;
            let state = AppState::new(paths.clone(), config.clone(), db);
            let fallback = paths.fallback;
            app.manage(state);

            if fallback {
                let st = app.state::<AppState>();
                if !*st.fallback_notified.lock() {
                    *st.fallback_notified.lock() = true;
                    let _ = app
                        .notification()
                        .builder()
                        .title("3D桌宠")
                        .body(format!(
                            "程序目录不可写，数据已回落到：{}",
                            paths.data_dir
                        ))
                        .show();
                }
            }


            let settings = config.get();
            autostart::repair_if_needed(app.handle(), settings.system.auto_start);

            if settings.reminder.enabled {
                app.state::<AppState>()
                    .reminder
                    .start(settings.reminder.interval_minutes);
            }

            tray::setup(app.handle())?;
            quick_add::start(app.handle().clone());
            reminder::spawn_loop(app.handle().clone());
            spawn_click_through(app.handle().clone());
            pet_health::start(app.handle().clone());

            // 首次运行标记
            if !settings.system.first_run_done {
                let _ = config.patch(serde_json::json!({
                    "system": { "firstRunDone": true }
                }));
                config.flush_now();
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "panel" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "pet" {
                    // 桌宠被销毁时 flush
                    if let Some(state) = window.try_state::<AppState>() {
                        state.config.flush_now();
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("运行 3D桌宠失败");
}

fn init_logger(data_dir: &str) {
    let path = log_file(data_dir);
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    if let Some(file) = file {
        let _ = simplelog::CombinedLogger::init(vec![
            simplelog::TermLogger::new(
                simplelog::LevelFilter::Info,
                simplelog::Config::default(),
                simplelog::TerminalMode::Mixed,
                simplelog::ColorChoice::Auto,
            ),
            simplelog::WriteLogger::new(
                simplelog::LevelFilter::Info,
                simplelog::Config::default(),
                file,
            ),
        ]);
    } else {
        let _ = simplelog::TermLogger::init(
            simplelog::LevelFilter::Info,
            simplelog::Config::default(),
            simplelog::TerminalMode::Mixed,
            simplelog::ColorChoice::Auto,
        );
    }
}

fn spawn_click_through(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_ignore: Option<bool> = None;
        loop {
            std::thread::sleep(Duration::from_millis(33)); // ~30Hz
            let Some(state) = app.try_state::<AppState>() else {
                continue;
            };
            let settings = state.config.get();
            if !settings.pet.click_through {
                if last_ignore != Some(false) {
                    if let Some(pet) = app.get_webview_window("pet") {
                        let _ = pet.set_ignore_cursor_events(false);
                    }
                    last_ignore = Some(false);
                }
                continue;
            }

            // 强制覆盖（拖拽/气泡/菜单）
            if let Some(force) = *state.force_cursor.read() {
                if last_ignore != Some(force) {
                    if let Some(pet) = app.get_webview_window("pet") {
                        let _ = pet.set_ignore_cursor_events(force);
                    }
                    last_ignore = Some(force);
                }
                continue;
            }

            let Some(pet) = app.get_webview_window("pet") else {
                continue;
            };
            if !pet.is_visible().unwrap_or(false) {
                std::thread::sleep(Duration::from_millis(220));
                continue;
            }

            let Ok(outer_pos) = pet.outer_position() else {
                continue;
            };
            let Ok(scale) = pet.scale_factor() else {
                continue;
            };
            let hit = *state.hit_area.read();
            if hit.r <= 0.0 {
                continue;
            }

            let (mx, my) = cursor_pos();
            let local_x = (mx - outer_pos.x as f64) / scale;
            let local_y = (my - outer_pos.y as f64) / scale;
            let dx = local_x - hit.cx;
            let dy = local_y - hit.cy;
            let inside = dx * dx + dy * dy <= hit.r * hit.r;
            let ignore = !inside;
            if last_ignore != Some(ignore) {
                let _ = pet.set_ignore_cursor_events(ignore);
                last_ignore = Some(ignore);
            }
        }
    });
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(lp_point: *mut Point) -> i32;
}

fn cursor_pos() -> (f64, f64) {
    let mut pt = Point { x: 0, y: 0 };
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x as f64, pt.y as f64)
}
