use super::archive::{self, Archive};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const KEEP_AUTO: usize = 7;
const INDEX: &str = "auto-index.json";

pub fn io_message(err: &io::Error) -> String {
    if cfg!(windows) && matches!(err.raw_os_error(), Some(112 | 39)) {
        return "磁盘空间不足".into();
    }
    match err.kind() {
        io::ErrorKind::StorageFull => "磁盘空间不足".into(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => "没有写入权限或目录只读".into(),
        _ => err.to_string(),
    }
}

fn write_synced(path: &Path, bytes: &[u8], exclusive: bool) -> io::Result<()> {
    let mut file = if exclusive { File::create_new(path)? } else { File::create(path)? };
    file.write_all(bytes)?;
    file.sync_all()
}

pub fn write_atomic(path: &Path, tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    let result = write_synced(tmp, bytes, false).and_then(|_| fs::rename(tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn dir(data_dir: &str) -> PathBuf {
    PathBuf::from(data_dir).join("backups")
}

pub fn file_name(kind: &str) -> String {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    format!(
        "{kind}-{}-{:03}.json",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 1000
    )
}

/// Write through a temporary sibling, verify it, then move it into place.
pub fn commit(path: &Path, archive: &Archive) -> Result<(), String> {
    commit_with(path, archive, |tmp, bytes| write_synced(tmp, bytes, true))
}

pub fn commit_with(
    path: &Path,
    archive: &Archive,
    write: impl FnOnce(&Path, &[u8]) -> io::Result<()>,
) -> Result<(), String> {
    let bytes = archive.to_bytes()?;
    let parent = path.parent().ok_or("备份路径无效")?;
    fs::create_dir_all(parent).map_err(|e| io_message(&e))?;
    let name = path.file_name().ok_or("备份路径无效")?.to_string_lossy();
    let tmp = parent.join(format!(".{name}.{}.tmp", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    let result = (|| {
        write(&tmp, &bytes).map_err(|e| io_message(&e))?;
        let back = fs::read_to_string(&tmp).map_err(|e| io_message(&e))?;
        let check = archive::decode(&back).map_err(|e| format!("备份校验失败：{e}"))?;
        if check.counts() != archive.counts() || back.as_bytes() != bytes.as_slice() {
            return Err("备份校验失败：写入内容不一致".to_string());
        }
        fs::rename(&tmp, path).map_err(|e| io_message(&e))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn save(data_dir: &str, kind: &str, archive: &mut Archive) -> Result<PathBuf, String> {
    archive.stamp(kind);
    let folder = dir(data_dir);
    let mut path = folder.join(file_name(kind));
    while path.exists() {
        path = folder.join(file_name(kind));
    }
    commit(&path, archive)?;
    Ok(path)
}

pub fn load(path: &Path) -> Result<Archive, String> {
    let size = fs::metadata(path).map_err(|e| io_message(&e))?.len();
    if size > archive::MAX_BYTES as u64 {
        return Err("备份文件过大".into());
    }
    let raw = fs::read_to_string(path).map_err(|e| io_message(&e))?;
    archive::decode(&raw)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEntry {
    pub file: String,
    pub day: String,
    pub at: String,
}

fn is_auto_name(name: &str) -> bool {
    name.starts_with("auto-")
        && name.ends_with(".json")
        && name[..name.len() - 5]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn auto_entries(data_dir: &str) -> Vec<AutoEntry> {
    let folder = dir(data_dir);
    let Ok(raw) = fs::read(folder.join(INDEX)) else {
        return Vec::new();
    };
    let entries: Vec<AutoEntry> = serde_json::from_slice(&raw).unwrap_or_default();
    entries
        .into_iter()
        .filter(|e| is_auto_name(&e.file) && folder.join(&e.file).is_file())
        .collect()
}

fn write_index(data_dir: &str, entries: &[AutoEntry]) -> Result<(), String> {
    let folder = dir(data_dir);
    let bytes = serde_json::to_vec_pretty(entries).map_err(|e| e.to_string())?;
    write_atomic(&folder.join(INDEX), &folder.join("auto-index.json.tmp"), &bytes).map_err(|e| io_message(&e))
}

pub fn save_auto(data_dir: &str, archive: &mut Archive, day: &str) -> Result<PathBuf, String> {
    let path = save(data_dir, "auto", archive)?;
    let mut entries = auto_entries(data_dir);
    entries.push(AutoEntry {
        file: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        day: day.into(),
        at: archive.meta.as_ref().map(|m| m.created_at.clone()).unwrap_or_default(),
    });
    let excess = entries.len().saturating_sub(KEEP_AUTO);
    let old: Vec<AutoEntry> = entries.drain(..excess).collect();
    if let Err(err) = write_index(data_dir, &entries) {
        let _ = fs::remove_file(&path);
        return Err(err);
    }
    for entry in old {
        let _ = fs::remove_file(dir(data_dir).join(entry.file));
    }
    Ok(path)
}

pub fn done_today(entries: &[AutoEntry], day: &str) -> bool {
    entries.iter().any(|e| e.day == day)
}
