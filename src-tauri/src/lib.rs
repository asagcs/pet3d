mod pet_place;
mod pet_pointer;
mod achievements;
mod autostart;
mod backup;
mod characters;
mod commands;
mod config;
mod db;
mod logging;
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
use paths::resolve_paths;
use state::AppState;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let app = app.clone();
            std::thread::spawn(move || {
                let _ = windows::show_panel(&app);
            });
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
            backup::backup_status,
            backup::backup_auto_now,
            backup::backup_save_as,
            backup::backup_read_auto,
            backup::backup_preview,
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
            reminder::work_hours_preview,
            commands::reminder_start,
            commands::reminder_stop,
            commands::reminder_snooze,
            commands::reminder_reset,
            progress::reminder_ack,
            progress::progress_report,
            progress::achievement_set_enabled,
            commands::mask_show,
            quick_add::quick_task,
            commands::mask_close_all,
            commands::pet_set_hit_area,
            commands::pet_set_ignore_cursor,
            commands::pet_save_position,
            commands::pet_set_scale,
            commands::pet_list_monitors,
            commands::pet_place_on_monitor,
            commands::pet_recover,
            commands::panel_show,
            characters::character_list,
            characters::character_active,
            characters::character_pick_folder,
            characters::character_scan,
            characters::character_stage,
            characters::character_cancel,
            characters::character_commit_import,
            characters::character_switch,
            characters::character_commit_switch,
            characters::character_switch_failed,
            characters::character_rename,
            characters::character_remove,
            characters::character_relink,
        ])
        .register_asynchronous_uri_scheme_protocol("petchar", |ctx, request, responder| {
            let data_dir = ctx
                .app_handle()
                .try_state::<AppState>()
                .map(|state| state.paths.data_dir.clone());
            let path = request.uri().path().to_string();
            tauri::async_runtime::spawn_blocking(move || {
                let response = match data_dir {
                    Some(dir) => characters::serve(&dir, &path),
                    None => tauri::http::Response::builder().status(503).body(Vec::new()).unwrap(),
                };
                responder.respond(response);
            });
        })
        .setup(|app| {
            let paths = resolve_paths();
            logging::init(&paths);
            log::info!("启动 桌宠 {} fallback={}", env!("CARGO_PKG_VERSION"), paths.fallback);

            let existed = std::path::Path::new(&paths.db_path).exists();
            let config = ConfigStore::load(std::path::PathBuf::from(&paths.settings_path))?;
            characters::clear_staging(&paths.data_dir);
            characters::bootstrap(&paths.data_dir, &config)?;
            let db = task_repo::open_db(&paths.db_path)?;
            let state = AppState::new(paths.clone(), config.clone(), db);
            backup::startup(&state, existed);
            let fallback = paths.fallback;
            app.manage(state);

            if fallback {
                let st = app.state::<AppState>();
                if !*st.fallback_notified.lock() {
                    *st.fallback_notified.lock() = true;
                    let _ = app
                        .notification()
                        .builder()
                        .title("桌宠")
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
                app.state::<AppState>()
                    .reminder
                    .apply_work_hours(&settings.reminder.work_hours);
            }

            tray::setup(app.handle())?;
            quick_add::start(app.handle().clone());
            reminder::spawn_loop(app.handle().clone());
            pet_pointer::start(app.handle().clone());
            pet_health::start(app.handle().clone());
            pet_place::start_watch(app.handle().clone());
            backup::start(app.handle().clone());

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
            if window.label() == "pet" {
                if matches!(event, tauri::WindowEvent::ScaleFactorChanged { .. }) {
                    crate::pet_place::apply(
                        window.app_handle(),
                        crate::pet_place::PlaceIntent::DisplayChange,
                    );
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("运行 桌宠失败");
}
