use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPaths {
    pub exe_dir: String,
    pub data_dir: String,
    pub db_path: String,
    pub settings_path: String,
    pub writable: bool,
    pub fallback: bool,
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn fallback_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("DoubaoPet3D")
}

fn probe_writable(dir: &Path) -> bool {
    if let Err(e) = fs::create_dir_all(dir) {
        log::warn!("创建数据目录失败 {:?}: {}", dir, e);
        return false;
    }
    let probe = dir.join(".write_probe");
    match fs::File::create(&probe).and_then(|mut f| f.write_all(b"ok")) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(e) => {
            log::warn!("数据目录不可写 {:?}: {}", dir, e);
            false
        }
    }
}

pub fn resolve_paths() -> AppPaths {
    let exe = exe_dir();
    let preferred = exe.join("data");
    let (data_dir, writable, fallback) = if probe_writable(&preferred) {
        log::info!("数据目录: {:?}（可写）", preferred);
        (preferred, true, false)
    } else {
        let fb = fallback_dir();
        let ok = probe_writable(&fb);
        log::warn!(
            "exe 旁 data 不可写，回落到 {:?}（writable={}）",
            fb,
            ok
        );
        (fb, ok, true)
    };

    let logs = data_dir.join("logs");
    let _ = fs::create_dir_all(&logs);

    AppPaths {
        exe_dir: exe.to_string_lossy().to_string(),
        data_dir: data_dir.to_string_lossy().to_string(),
        db_path: data_dir.join("task.db").to_string_lossy().to_string(),
        settings_path: data_dir.join("settings.json").to_string_lossy().to_string(),
        writable,
        fallback,
    }
}

pub fn log_file(data_dir: &str) -> PathBuf {
    PathBuf::from(data_dir).join("logs").join("app.log")
}
