mod archive;
mod restore;
mod store;
#[cfg(test)]
mod tests;
use crate::state::AppState;
use parking_lot::Mutex;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
pub use store::write_atomic;
use tauri::{AppHandle, Emitter, Manager, State};

const START_DELAY: Duration = Duration::from_secs(20);
const CHECK: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(15 * 60);
const MAX_RETRY: Duration = Duration::from_secs(2 * 3600);

#[derive(Default)]
pub struct Coordinator {
    writer: Mutex<()>,
    status: Mutex<Health>,
    exiting: AtomicBool,
}

#[derive(Default)]
struct Health {
    error: Option<String>,
    failures: u32,
    retry_at: Option<Instant>,
    notice: Option<String>,
}

fn retry_delay(failures: u32) -> Duration {
    RETRY.saturating_mul(1 << failures.saturating_sub(1).min(3)).min(MAX_RETRY)
}

impl Coordinator {
    pub fn shutdown(&self) {
        self.exiting.store(true, Ordering::SeqCst);
    }

    fn lock(&self) -> Result<parking_lot::MutexGuard<'_, ()>, String> {
        self.writer.try_lock().ok_or_else(|| "正在进行另一项备份或恢复，请稍后再试".into())
    }

    fn record(&self, result: &Result<PathBuf, String>) {
        let mut health = self.status.lock();
        match result {
            Ok(_) => {
                health.error = None;
                health.failures = 0;
                health.retry_at = None;
            }
            Err(err) => {
                health.failures += 1;
                health.retry_at = Some(Instant::now() + retry_delay(health.failures));
                health.error = Some(err.clone());
            }
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    enabled: bool,
    last_success: Option<String>,
    count: usize,
    keep: usize,
    directory: String,
    error: Option<String>,
    notice: Option<String>,
    retry_in_minutes: Option<u64>,
    snapshots: Vec<store::AutoEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    app_version: Option<String>,
    created_at: Option<String>,
    kind: Option<String>,
    counts: archive::Counts,
    missing_characters: Vec<String>,
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn status_of(state: &AppState) -> BackupStatus {
    let data = &state.paths.data_dir;
    let mut snapshots = store::auto_entries(data);
    snapshots.reverse();
    let health = state.backup.status.lock();
    BackupStatus {
        enabled: state.config.get().system.auto_backup,
        last_success: snapshots.first().map(|e| e.at.clone()),
        count: snapshots.len(),
        keep: store::KEEP_AUTO,
        directory: store::dir(data).to_string_lossy().into_owned(),
        error: health.error.clone(),
        notice: health.notice.clone(),
        retry_in_minutes: health
            .retry_at
            .map(|at| at.saturating_duration_since(Instant::now()).as_secs().div_ceil(60)),
        snapshots,
    }
}

fn snapshot(state: &AppState) -> Result<archive::Archive, String> {
    let db = state.db.lock();
    restore::capture(&db, &state.config, &state.paths.data_dir)
}

fn blocked(state: &AppState) -> bool {
    state.backup.exiting.load(Ordering::SeqCst)
        || state.mask_session.lock().is_some()
        || crate::characters::switching()
        || restore::marker_path(&state.paths.data_dir).exists()
}

fn auto_now(state: &AppState, force: bool) -> Option<Result<PathBuf, String>> {
    let data = &state.paths.data_dir;
    let day = today();
    if !force {
        if !state.config.get().system.auto_backup || blocked(state) {
            return None;
        }
        if state.backup.status.lock().retry_at.is_some_and(|at| Instant::now() < at) {
            return None;
        }
        if store::done_today(&store::auto_entries(data), &day) {
            return None;
        }
    }
    let Ok(_writer) = state.backup.lock() else {
        return force.then(|| Err("正在进行另一项备份或恢复，请稍后再试".into()));
    };
    let result = match snapshot(state) {
        Ok(archive) if archive.is_blank() && !force => return None,
        Ok(mut archive) => store::save_auto(data, &mut archive, &day),
        Err(err) => Err(err),
    };
    state.backup.record(&result);
    match &result {
        Ok(_) => log::info!("自动备份完成"),
        Err(err) => log::warn!("自动备份失败: {err}"),
    }
    Some(result)
}

/// Runs once during startup, before any window or scheduler touches the data.
pub fn startup(state: &AppState, existed: bool) {
    let data = &state.paths.data_dir;
    match restore::recover(&state.db.lock(), &state.config, data) {
        Ok(true) => {
            log::warn!("上次恢复被中断，已回退到恢复前的数据");
            state.backup.status.lock().notice = Some("上次恢复被中断，已回退到恢复前的数据。".into());
        }
        Ok(false) => {}
        Err(err) => {
            log::error!("恢复回退失败: {err}");
            state.backup.status.lock().notice =
                Some(format!("上次恢复被中断且回退失败：{err}。可在备份目录中找到恢复前快照。"));
            return;
        }
    }
    let version_file = PathBuf::from(data).join("app-version");
    let current = env!("CARGO_PKG_VERSION");
    let previous = std::fs::read_to_string(&version_file).unwrap_or_default();
    if previous.trim() == current {
        return;
    }
    if existed {
        let saved = snapshot(state).and_then(|mut archive| {
            if archive.is_blank() {
                Ok(())
            } else {
                store::save(data, "before-upgrade", &mut archive).map(|_| ())
            }
        });
        if let Err(err) = saved {
            log::warn!("升级快照失败: {err}");
            return;
        }
    }
    let _ = write_atomic(&version_file, &version_file.with_extension("tmp"), current.as_bytes());
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(START_DELAY);
        loop {
            let state = app.state::<AppState>();
            if state.backup.exiting.load(Ordering::SeqCst) {
                return;
            }
            if auto_now(&state, false).is_some() {
                let _ = app.emit("backup://status", status_of(&state));
            }
            std::thread::sleep(CHECK);
        }
    });
}

async fn background<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle, &AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        work(&app, &state)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn backup_status(state: State<AppState>) -> BackupStatus {
    status_of(&state)
}

#[tauri::command]
pub async fn backup_auto_now(app: AppHandle) -> Result<BackupStatus, String> {
    background(app, |app, state| {
        if blocked(state) {
            return Err("当前正在休息、切换角色或恢复数据，请稍后再试".into());
        }
        let result = auto_now(state, true).unwrap_or_else(|| Err("备份未执行".into()));
        let status = status_of(state);
        let _ = app.emit("backup://status", &status);
        result.map(|_| status)
    })
    .await
}

#[tauri::command]
pub async fn backup_export(app: AppHandle) -> Result<String, String> {
    background(app, |_, state| {
        let _writer = state.backup.lock()?;
        let mut archive = snapshot(state)?;
        let path = store::save(&state.paths.data_dir, "manual", &mut archive)?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn backup_save_as(app: AppHandle) -> Result<Option<String>, String> {
    background(app, |_, state| {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.SaveFileDialog
$dialog.Title = '另存桌宠备份'
$dialog.Filter = 'JSON 备份 (*.json)|*.json'
$dialog.DefaultExt = 'json'
$dialog.FileName = $env:PET3D_DIALOG_ARG
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
  Write-Output $dialog.FileName
}
"#;
        let Some(target) = crate::characters::dialog(script, &store::file_name("manual"))? else {
            return Ok(None);
        };
        let path = PathBuf::from(&target);
        if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("json")) != Some(true) {
            return Err("请使用 .json 文件名".into());
        }
        let data = PathBuf::from(&state.paths.data_dir);
        let parent = path.parent().and_then(|p| std::fs::canonicalize(p).ok()).ok_or("目标目录不存在")?;
        if std::fs::canonicalize(&data).is_ok_and(|d| parent.starts_with(d)) {
            return Err("请选择数据目录以外的位置，或使用“导出备份”".into());
        }
        let _writer = state.backup.lock()?;
        let mut archive = snapshot(state)?;
        archive.stamp("manual");
        store::commit(&path, &archive)?;
        Ok(Some(target))
    })
    .await
}

#[tauri::command]
pub fn backup_folder(state: State<AppState>) -> Result<(), String> {
    let dir = store::dir(&state.paths.data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| store::io_message(&e))?;
    std::process::Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn backup_read_auto(state: State<AppState>, file: String) -> Result<String, String> {
    let data = &state.paths.data_dir;
    if !store::auto_entries(data).iter().any(|e| e.file == file) {
        return Err("找不到这个自动快照".into());
    }
    std::fs::read_to_string(store::dir(data).join(file)).map_err(|e| store::io_message(&e))
}

#[tauri::command]
pub async fn backup_preview(app: AppHandle, raw: String) -> Result<Preview, String> {
    background(app, move |_, state| {
        let archive = archive::decode(&raw)?;
        archive::preflight(&archive)?;
        let meta = archive.meta.clone();
        Ok(Preview {
            app_version: meta.as_ref().map(|m| m.app_version.clone()),
            created_at: meta.as_ref().map(|m| m.created_at.clone()),
            kind: meta.map(|m| m.kind),
            counts: archive.counts(),
            missing_characters: crate::characters::missing_models(&state.paths.data_dir, &archive.characters),
        })
    })
    .await
}

#[tauri::command]
pub async fn backup_restore(app: AppHandle, raw: String) -> Result<String, String> {
    background(app, move |app, state| {
        let _writer = state.backup.lock()?;
        let archive = archive::decode(&raw)?;
        let result = {
            let _gate = state.break_gate.try_lock().ok_or("正在处理提醒，请稍后再试")?;
            if state.mask_session.lock().is_some() || app.webview_windows().keys().any(|k| k.starts_with("mask-")) {
                return Err("请在休息遮罩关闭后恢复".into());
            }
            if crate::characters::switching() {
                return Err("正在切换角色，请稍后再恢复".into());
            }
            let db = state.db.lock();
            restore::run(&db, &state.config, &state.paths.data_dir, &archive)
        };
        if result.as_ref().map_or_else(|e| e.starts_with("恢复失败"), |_| true) {
            refresh(app, state);
        }
        result.map(|path| path.to_string_lossy().into_owned())
    })
    .await
}

fn refresh(app: &AppHandle, state: &AppState) {
    let next = state.config.get();
    if next.reminder.enabled {
        state.reminder.start(next.reminder.interval_minutes);
        state.reminder.apply_work_hours(&next.reminder.work_hours);
    } else {
        state.reminder.stop();
    }
    if !next.reminder.follow_up_notice {
        state.reminder.cancel_follow_up();
    }
    let _ = crate::reminder::publish(app, &state.reminder_status());
    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_always_on_top(next.pet.always_on_top);
        crate::pet_place::after_scale(app);
    }
    let _ = app.emit("settings://changed", &next);
    let _ = app.emit("task://changed", serde_json::json!({"reason":"restore_backup"}));
    let _ = app.emit("progress://restored", ());
    let _ = app.emit("character://library", ());
    if let Ok(view) = crate::characters::active_view(state) {
        let _ = app.emit("character://changed", view);
    }
    crate::tray::refresh_task_label(app);
}
