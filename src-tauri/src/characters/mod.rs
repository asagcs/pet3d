mod validate;
#[cfg(test)]
mod tests;

use crate::config::{clamp_opacity, ConfigStore, Settings};
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use validate::{copy_declared, inspect_model, scan_entries, InspectReport, ModelEntry};

pub const BUILTIN_ID: &str = "builtin-mao";
const PROFILE: &str = "profile.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionRef {
    pub group: String,
    pub index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub model_entry: String,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub personality: String,
    #[serde(default = "default_on")]
    pub flirty_dialogue: bool,
    #[serde(default)]
    pub motions: std::collections::BTreeMap<String, MotionRef>,
    #[serde(default)]
    pub faces: std::collections::BTreeMap<String, String>,
}

fn default_scale() -> f64 {
    1.0
}
fn default_opacity() -> f64 {
    1.0
}
fn default_on() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterView {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub active: bool,
    pub needs_relink: bool,
    pub model_url: String,
    pub scale: f64,
    pub opacity: f64,
    pub personality: String,
    pub flirty_dialogue: bool,
    pub motions: std::collections::BTreeMap<String, MotionRef>,
    pub faces: std::collections::BTreeMap<String, String>,
    pub missing_optional: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CharacterBackup {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub model_entry: String,
    pub scale: f64,
    pub opacity: f64,
    pub personality: String,
    pub flirty_dialogue: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageResult {
    pub token: String,
    pub report: InspectReport,
    pub model_url: String,
}

/// Serializes writes to the character library.
pub static LIBRARY: parking_lot::ReentrantMutex<()> = parking_lot::ReentrantMutex::new(());
static PICKED: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);
static SWITCHING: parking_lot::Mutex<Option<std::time::Instant>> = parking_lot::Mutex::new(None);

pub fn switching() -> bool {
    SWITCHING
        .lock()
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(30))
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id != "tmp"
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn check_id(id: &str) -> Result<(), String> {
    if valid_id(id) {
        Ok(())
    } else {
        Err("角色标识无效".into())
    }
}

fn picked_root(path: &str) -> Result<PathBuf, String> {
    match PICKED.lock().as_deref() {
        Some(chosen) if chosen == path => Ok(PathBuf::from(chosen)),
        _ => Err("请先通过文件夹选择器选择角色目录".into()),
    }
}

fn library_dir(data_dir: &str) -> PathBuf {
    PathBuf::from(data_dir).join("characters")
}

fn profile_path(data_dir: &str, id: &str) -> PathBuf {
    library_dir(data_dir).join(id).join(PROFILE)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    crate::backup::write_atomic(path, &tmp, bytes).map_err(|e| format!("无法保存角色配置: {e}"))
}

fn builtin_profile(settings: &Settings) -> CharacterProfile {
    let mut motions = std::collections::BTreeMap::new();
    for (name, group, index) in [
        ("idle", "Idle", 0),
        ("idle_alt", "Idle", 1),
        ("tap_head", "TapBody", 0),
        ("click_happy", "TapBody", 2),
        ("click_annoyed", "TapBody", 4),
        ("whisper", "TapBody", 0),
        ("remind", "TapBody", 1),
        ("finish", "TapBody", 3),
        ("stretch", "TapBody", 5),
        ("drag", "TapBody", 1),
        ("walk_left", "TapBody", 2),
        ("walk_right", "TapBody", 2),
        ("sleep", "Idle", 0),
    ] {
        motions.insert(name.into(), MotionRef { group: group.into(), index });
    }
    let mut faces = std::collections::BTreeMap::new();
    for (name, face) in [
        ("idle", "exp_01"),
        ("idle_alt", "exp_02"),
        ("tap_head", "exp_06"),
        ("click_happy", "exp_02"),
        ("click_annoyed", "exp_08"),
        ("whisper", "exp_06"),
        ("remind", "exp_07"),
        ("finish", "exp_04"),
        ("stretch", "exp_02"),
        ("sleep", "exp_03"),
        ("drag", "exp_07"),
    ] {
        faces.insert(name.into(), face.into());
    }
    CharacterProfile {
        id: BUILTIN_ID.into(),
        name: "Mao".into(),
        builtin: true,
        model_entry: "Mao.model3.json".into(),
        scale: settings.pet.scale,
        opacity: settings.pet.opacity,
        personality: settings.pet.personality.clone(),
        flirty_dialogue: settings.pet.flirty_dialogue,
        motions,
        faces,
    }
}

fn load_profile(data_dir: &str, id: &str) -> Result<CharacterProfile, String> {
    check_id(id)?;
    let raw = fs::read_to_string(profile_path(data_dir, id)).map_err(|_| "角色不存在".to_string())?;
    let mut profile: CharacterProfile =
        serde_json::from_str(&raw).map_err(|_| "角色配置损坏".to_string())?;
    profile.id = id.into();
    profile.builtin = id == BUILTIN_ID;
    Ok(profile)
}

fn save_profile(data_dir: &str, profile: &CharacterProfile) -> Result<(), String> {
    check_id(&profile.id)?;
    write_atomic(
        &profile_path(data_dir, &profile.id),
        &serde_json::to_vec_pretty(profile).map_err(|e| e.to_string())?,
    )
}

fn model_ready(data_dir: &str, profile: &CharacterProfile) -> bool {
    if profile.builtin {
        return true;
    }
    let Ok(entry) = validate::safe_relative(&profile.model_entry) else {
        return false;
    };
    library_dir(data_dir)
        .join(&profile.id)
        .join("model")
        .join(entry)
        .is_file()
}

fn encode_path(path: &str) -> String {
    let mut out = String::new();
    for b in path.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn model_url(profile: &CharacterProfile) -> String {
    if profile.builtin {
        "/live2d/models/Mao/Mao.model3.json".into()
    } else {
        format!(
            "http://petchar.localhost/{}/{}",
            profile.id,
            encode_path(&profile.model_entry)
        )
    }
}

fn view_of(data_dir: &str, profile: &CharacterProfile, active: &str) -> CharacterView {
    CharacterView {
        id: profile.id.clone(),
        name: profile.name.clone(),
        builtin: profile.builtin,
        active: profile.id == active,
        needs_relink: !model_ready(data_dir, profile),
        model_url: model_url(profile),
        scale: profile.scale,
        opacity: profile.opacity,
        personality: profile.personality.clone(),
        flirty_dialogue: profile.flirty_dialogue,
        motions: profile.motions.clone(),
        faces: profile.faces.clone(),
        missing_optional: Vec::new(),
    }
}

fn list_ids(data_dir: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let Ok(entries) = fs::read_dir(library_dir(data_dir)) else {
        return ids;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_id(&name) {
            continue;
        }
        if entry.path().join(PROFILE).is_file() {
            ids.push(name);
        }
    }
    ids.sort();
    ids
}

fn infer_mapping(model_dir: &Path, entry: &str) -> (std::collections::BTreeMap<String, MotionRef>, std::collections::BTreeMap<String, String>, Vec<String>) {
    let mut motions = std::collections::BTreeMap::new();
    let mut faces = std::collections::BTreeMap::new();
    let mut missing = Vec::new();
    let path = model_dir.join(entry);
    let Ok(raw) = fs::read_to_string(path) else {
        return (motions, faces, missing);
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (motions, faces, missing);
    };
    let refs = json.get("FileReferences").cloned().unwrap_or(serde_json::Value::Null);
    let groups = refs.get("Motions").and_then(|v| v.as_object());
    let pick = |preferred: &[&str], index: usize| -> MotionRef {
        if let Some(groups) = groups {
            for name in preferred {
                if let Some(list) = groups.get(*name).and_then(|v| v.as_array()) {
                    if !list.is_empty() {
                        return MotionRef {
                            group: (*name).into(),
                            index: index.min(list.len() - 1),
                        };
                    }
                }
            }
            if let Some((name, list)) = groups.iter().next() {
                let len = list.as_array().map(|a| a.len()).unwrap_or(1).max(1);
                return MotionRef {
                    group: name.clone(),
                    index: index.min(len - 1),
                };
            }
        }
        MotionRef { group: "Idle".into(), index: 0 }
    };
    for (action, prefs, index) in [
        ("idle", &["Idle"][..], 0),
        ("idle_alt", &["Idle"][..], 1),
        ("tap_head", &["TapHead", "TapBody", "Tap"][..], 0),
        ("click_happy", &["TapBody", "Tap"][..], 2),
        ("click_annoyed", &["TapBody", "Tap"][..], 4),
        ("whisper", &["TapBody", "Tap"][..], 0),
        ("remind", &["TapBody", "Tap"][..], 1),
        ("finish", &["TapBody", "Tap"][..], 3),
        ("stretch", &["TapBody", "Tap"][..], 5),
        ("drag", &["TapBody", "Tap"][..], 1),
        ("walk_left", &["TapBody", "Tap"][..], 2),
        ("walk_right", &["TapBody", "Tap"][..], 2),
        ("sleep", &["Idle"][..], 0),
    ] {
        motions.insert(action.into(), pick(prefs, index));
    }
    if groups.is_none() {
        missing.push("动作".into());
    }
    let expressions = refs.get("Expressions").and_then(|v| v.as_array());
    let face = |wanted: &str, fallback: &str| -> String {
        if let Some(list) = expressions {
            if list.iter().any(|item| item.get("Name").and_then(|n| n.as_str()) == Some(wanted)) {
                return wanted.into();
            }
            if let Some(first) = list.first().and_then(|item| item.get("Name")).and_then(|n| n.as_str()) {
                return first.into();
            }
        }
        fallback.into()
    };
    if expressions.map(|a| a.is_empty()).unwrap_or(true) {
        missing.push("表情".into());
    } else {
        for (action, name) in [
            ("idle", "exp_01"),
            ("tap_head", "exp_06"),
            ("click_happy", "exp_02"),
            ("click_annoyed", "exp_08"),
            ("remind", "exp_07"),
            ("finish", "exp_04"),
            ("sleep", "exp_03"),
        ] {
            faces.insert(action.into(), face(name, "exp_01"));
        }
    }
    (motions, faces, missing)
}

pub fn bootstrap(data_dir: &str, config: &Arc<ConfigStore>) -> Result<(), String> {
    let _guard = LIBRARY.lock();
    fs::create_dir_all(library_dir(data_dir)).map_err(|e| e.to_string())?;
    let settings = config.get();
    if !profile_path(data_dir, BUILTIN_ID).is_file() {
        save_profile(data_dir, &builtin_profile(&settings))?;
    }
    let mut active = settings.active_character_id.clone();
    if active.is_empty() {
        active = BUILTIN_ID.into();
    }
    let profile = load_profile(data_dir, &active).ok();
    let usable = profile.as_ref().filter(|p| model_ready(data_dir, p));
    let chosen = if let Some(profile) = usable {
        profile.clone()
    } else {
        load_profile(data_dir, BUILTIN_ID)?
    };
    apply_profile(config, &chosen)?;
    Ok(())
}

fn apply_profile(config: &Arc<ConfigStore>, profile: &CharacterProfile) -> Result<Settings, String> {
    config.patch(serde_json::json!({
        "activeCharacterId": profile.id,
        "pet": {
            "scale": profile.scale,
            "opacity": profile.opacity,
            "personality": profile.personality,
            "flirtyDialogue": profile.flirty_dialogue
        }
    }))
}

pub fn clear_staging(data_dir: &str) {
    let _ = fs::remove_dir_all(library_dir(data_dir).join(".tmp"));
}

pub fn sync_active_prefs(data_dir: &str, settings: &Settings) -> Result<(), String> {
    let _guard = LIBRARY.lock();
    let id = if settings.active_character_id.is_empty() {
        BUILTIN_ID
    } else {
        settings.active_character_id.as_str()
    };
    let mut profile = load_profile(data_dir, id).or_else(|_| load_profile(data_dir, BUILTIN_ID))?;
    profile.scale = settings.pet.scale.clamp(0.6, 1.6);
    profile.opacity = clamp_opacity(settings.pet.opacity);
    profile.personality = settings.pet.personality.clone();
    profile.flirty_dialogue = settings.pet.flirty_dialogue;
    save_profile(data_dir, &profile)
}

pub fn export_backup(data_dir: &str) -> Vec<CharacterBackup> {
    list_ids(data_dir)
        .into_iter()
        .filter_map(|id| load_profile(data_dir, &id).ok())
        .map(|p| CharacterBackup {
            id: p.id,
            name: p.name,
            builtin: p.builtin,
            model_entry: p.model_entry,
            scale: p.scale,
            opacity: p.opacity,
            personality: p.personality,
            flirty_dialogue: p.flirty_dialogue,
        })
        .collect()
}

pub fn validate_backup(items: &[CharacterBackup], active: &str) -> Result<(), String> {
    if !active.is_empty() && !valid_id(active) {
        return Err("备份中的角色标识无效".into());
    }
    let mut seen = std::collections::HashSet::new();
    for item in items {
        if !valid_id(&item.id) || !seen.insert(item.id.as_str()) {
            return Err("备份中的角色标识无效".into());
        }
        if !item.model_entry.is_empty() && validate::safe_relative(&item.model_entry).is_err() {
            return Err("备份中的角色模型路径越界".into());
        }
        if !item.scale.is_finite() || !item.opacity.is_finite() {
            return Err("备份中的角色设置无效".into());
        }
    }
    Ok(())
}

pub fn missing_models(data_dir: &str, items: &[CharacterBackup]) -> Vec<String> {
    items
        .iter()
        .filter(|item| item.id != BUILTIN_ID && valid_id(&item.id))
        .filter(|item| {
            validate::safe_relative(&item.model_entry)
                .map(|entry| !library_dir(data_dir).join(&item.id).join("model").join(entry).is_file())
                .unwrap_or(true)
        })
        .map(|item| item.name.clone())
        .collect()
}

/// Drop placeholder profiles that a failed restore added.
pub fn drop_added(data_dir: &str, keep: &[CharacterBackup]) -> Result<(), String> {
    let _guard = LIBRARY.lock();
    for id in list_ids(data_dir) {
        if id == BUILTIN_ID || keep.iter().any(|item| item.id == id) {
            continue;
        }
        let dir = library_dir(data_dir).join(&id);
        if !dir.join("model").exists() {
            fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn restore_backup(data_dir: &str, items: &[CharacterBackup], config: &Arc<ConfigStore>) -> Result<(), String> {
    let _guard = LIBRARY.lock();
    validate_backup(items, &config.get().active_character_id)?;
    fs::create_dir_all(library_dir(data_dir)).map_err(|e| e.to_string())?;
    if !profile_path(data_dir, BUILTIN_ID).is_file() {
        save_profile(data_dir, &builtin_profile(&config.get()))?;
    }
    if items.is_empty() {
        // Backups from before the character library describe the built-in character.
        let mut settings = config.get();
        settings.active_character_id = BUILTIN_ID.into();
        sync_active_prefs(data_dir, &settings)?;
        config.patch(serde_json::json!({ "activeCharacterId": BUILTIN_ID }))?;
        return bootstrap(data_dir, config);
    }
    for item in items {
        let mut profile = load_profile(data_dir, &item.id).unwrap_or(CharacterProfile {
            id: item.id.clone(),
            name: item.name.clone(),
            builtin: item.id == BUILTIN_ID,
            model_entry: item.model_entry.clone(),
            scale: item.scale,
            opacity: item.opacity,
            personality: item.personality.clone(),
            flirty_dialogue: item.flirty_dialogue,
            motions: Default::default(),
            faces: Default::default(),
        });
        profile.name = item.name.clone();
        profile.scale = item.scale.clamp(0.6, 1.6);
        profile.opacity = clamp_opacity(item.opacity);
        profile.personality = item.personality.clone();
        profile.flirty_dialogue = item.flirty_dialogue;
        if !item.model_entry.is_empty() && !model_ready(data_dir, &profile) {
            profile.model_entry = item.model_entry.clone();
        }
        save_profile(data_dir, &profile)?;
    }
    bootstrap(data_dir, config)
}

fn mask_blocked(state: &AppState) -> Result<(), String> {
    if state.mask_session.lock().is_some() {
        Err("休息遮罩期间不能切换角色".into())
    } else {
        Ok(())
    }
}

fn new_id() -> String {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    format!(
        "c{:x}{:x}{:x}",
        chrono::Utc::now().timestamp_millis(),
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

pub fn dialog(script: &str, arg: &str) -> Result<Option<String>, String> {
    let mut command = std::process::Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-STA", "-Command", script])
        .env("PET3D_DIALOG_ARG", arg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|e| format!("无法打开选择窗口: {e}"))?;
    if !output.status.success() {
        return Err("选择窗口失败".into());
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((!path.is_empty()).then_some(path))
}

fn pick_folder() -> Result<Option<String>, String> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dialog = New-Object System.Windows.Forms.FolderBrowserDialog
$dialog.Description = '选择包含 .model3.json 的角色目录'
$dialog.ShowNewFolderButton = $false
if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
  Write-Output $dialog.SelectedPath
}
"#;
    dialog(script, "")
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(value) = input.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mime_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "application/octet-stream",
    }
}

pub fn serve(data_dir: &str, uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let fail = |status: u16, message: &str| {
        tauri::http::Response::builder()
            .status(status)
            .header("Access-Control-Allow-Origin", "*")
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(message.as_bytes().to_vec())
            .unwrap()
    };
    let decoded = percent_decode(uri_path.trim_start_matches('/'));
    let mut parts = decoded.split('/');
    let Some(head) = parts.next() else {
        return fail(400, "路径无效");
    };
    let rest: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    if rest.is_empty() {
        return fail(400, "路径无效");
    }
    let relative = match validate::safe_relative(&rest.join("/")) {
        Ok(path) => path,
        Err(err) => return fail(403, &err),
    };
    let library = library_dir(data_dir);
    let (owner, relative) = if head == "tmp" {
        if rest.len() < 2 {
            return fail(400, "路径无效");
        }
        if !valid_id(rest[0]) {
            return fail(403, "角色无效");
        }
        let rel = match validate::safe_relative(&rest[1..].join("/")) {
            Ok(path) => path,
            Err(err) => return fail(403, &err),
        };
        (PathBuf::from(".tmp").join(rest[0]), rel)
    } else {
        if !valid_id(head) {
            return fail(403, "角色无效");
        }
        (PathBuf::from(head), relative)
    };
    if !validate::allowed_ext(&relative) {
        return fail(403, "不支持的资源类型");
    }
    let mut file = library;
    if validate::is_link(&file) {
        return fail(403, "拒绝链接");
    }
    for part in owner.join("model").join(relative).components() {
        file.push(part);
        if validate::is_link(&file) {
            return fail(403, "拒绝链接");
        }
    }
    read_file(file)
}

fn read_file(file: PathBuf) -> tauri::http::Response<Vec<u8>> {
    match fs::read(&file) {
        Ok(bytes) => tauri::http::Response::builder()
            .status(200)
            .header("Access-Control-Allow-Origin", "*")
            .header("Content-Type", mime_of(&file))
            .body(bytes)
            .unwrap(),
        Err(_) => tauri::http::Response::builder()
            .status(404)
            .header("Access-Control-Allow-Origin", "*")
            .body(b"missing".to_vec())
            .unwrap(),
    }
}

#[tauri::command]
pub fn character_list(state: State<AppState>) -> Result<Vec<CharacterView>, String> {
    let data = &state.paths.data_dir;
    let active = state.config.get().active_character_id;
    Ok(list_ids(data)
        .into_iter()
        .filter_map(|id| load_profile(data, &id).ok())
        .map(|profile| view_of(data, &profile, &active))
        .collect())
}

pub fn active_view(state: &AppState) -> Result<CharacterView, String> {
    let data = &state.paths.data_dir;
    let settings = state.config.get();
    let profile = match load_profile(data, &settings.active_character_id) {
        Ok(p) if model_ready(data, &p) => p,
        _ => load_profile(data, BUILTIN_ID)?,
    };
    Ok(view_of(data, &profile, &profile.id))
}

#[tauri::command]
pub fn character_active(state: State<AppState>) -> Result<CharacterView, String> {
    active_view(&state)
}

#[tauri::command]
pub async fn character_pick_folder() -> Result<Option<String>, String> {
    let chosen = tauri::async_runtime::spawn_blocking(pick_folder)
        .await
        .map_err(|e| e.to_string())??;
    *PICKED.lock() = chosen.clone();
    Ok(chosen)
}

#[tauri::command]
pub async fn character_scan(path: String) -> Result<Vec<ModelEntry>, String> {
    let root = picked_root(&path)?;
    tauri::async_runtime::spawn_blocking(move || scan_entries(&root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn character_stage(app: AppHandle, path: String, entry: String) -> Result<StageResult, String> {
    let root = picked_root(&path)?;
    let data = app.state::<AppState>().paths.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || stage(&data, &root, &entry))
        .await
        .map_err(|e| e.to_string())?
}

fn stage(data: &str, root: &Path, entry: &str) -> Result<StageResult, String> {
    let report = inspect_model(root, entry)?;
    let token = new_id();
    let tmp = library_dir(data).join(".tmp").join(&token);
    let dest = tmp.join("model");
    let copied = copy_declared(root, &report, &dest).and_then(|_| inspect_model(&dest, &report.entry));
    if let Err(err) = copied {
        let _ = fs::remove_dir_all(&tmp);
        return Err(err);
    }
    Ok(StageResult {
        model_url: format!("http://petchar.localhost/tmp/{token}/{}", encode_path(&report.entry)),
        token,
        report,
    })
}

#[tauri::command]
pub fn character_cancel(state: State<AppState>, token: String) -> Result<(), String> {
    check_id(&token)?;
    let dir = library_dir(&state.paths.data_dir).join(".tmp").join(token);
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn character_commit_import(
    app: AppHandle,
    state: State<AppState>,
    token: String,
    name: String,
) -> Result<CharacterView, String> {
    mask_blocked(&state)?;
    check_id(&token)?;
    let _guard = LIBRARY.lock();
    let tmp = library_dir(&state.paths.data_dir).join(".tmp").join(&token);
    let model = tmp.join("model");
    let entries = scan_entries(&model)?;
    let entry = entries[0].relative.clone();
    let report = inspect_model(&model, &entry)?;
    let id = new_id();
    let dest = library_dir(&state.paths.data_dir).join(&id);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    fs::rename(&model, dest.join("model")).map_err(|e| format!("无法保存角色: {e}"))?;
    let _ = fs::remove_dir_all(&tmp);
    let (motions, faces, missing) = infer_mapping(&dest.join("model"), &report.entry);
    let current = state.config.get();
    let profile = CharacterProfile {
        id: id.clone(),
        name: if name.trim().is_empty() { report.name.clone() } else { name.trim().into() },
        builtin: false,
        model_entry: report.entry,
        scale: current.pet.scale,
        opacity: current.pet.opacity,
        personality: current.pet.personality.clone(),
        flirty_dialogue: current.pet.flirty_dialogue,
        motions,
        faces,
    };
    save_profile(&state.paths.data_dir, &profile)?;
    let mut view = view_of(&state.paths.data_dir, &profile, &current.active_character_id);
    view.missing_optional = missing;
    let _ = app.emit("character://library", ());
    Ok(view)
}

#[tauri::command]
pub fn character_switch(app: AppHandle, state: State<AppState>, id: String) -> Result<CharacterView, String> {
    mask_blocked(&state)?;
    let profile = load_profile(&state.paths.data_dir, &id)?;
    if !model_ready(&state.paths.data_dir, &profile) {
        return Err("角色模型缺失，请重新关联".into());
    }
    let view = view_of(&state.paths.data_dir, &profile, &state.config.get().active_character_id);
    *SWITCHING.lock() = Some(std::time::Instant::now());
    let _ = app.emit("character://prepare", &view);
    Ok(view)
}

#[tauri::command]
pub fn character_switch_failed(app: AppHandle, id: String) {
    *SWITCHING.lock() = None;
    log::warn!("角色切换失败，已保留原角色");
    let _ = app.emit("character://failed", id);
}

#[tauri::command]
pub fn character_commit_switch(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<Settings, String> {
    mask_blocked(&state)?;
    let profile = load_profile(&state.paths.data_dir, &id)?;
    if !model_ready(&state.paths.data_dir, &profile) {
        return Err("角色模型缺失，请重新关联".into());
    }
    let next = apply_profile(&state.config, &profile)?;
    state.config.persist()?;
    *SWITCHING.lock() = None;
    if let Some(pet) = app.get_webview_window("pet") {
        let (base_w, base_h) = crate::windows::PET_SIZE;
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            base_w * next.pet.scale,
            base_h * next.pet.scale,
        )));
        crate::pet_place::after_scale(&app);
    }
    let _ = app.emit("settings://changed", &next);
    let _ = app.emit("character://changed", view_of(&state.paths.data_dir, &profile, &id));
    Ok(next)
}

#[tauri::command]
pub fn character_rename(state: State<AppState>, id: String, name: String) -> Result<CharacterView, String> {
    let _guard = LIBRARY.lock();
    let mut profile = load_profile(&state.paths.data_dir, &id)?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("昵称不能为空".into());
    }
    profile.name = trimmed.into();
    save_profile(&state.paths.data_dir, &profile)?;
    Ok(view_of(
        &state.paths.data_dir,
        &profile,
        &state.config.get().active_character_id,
    ))
}

#[tauri::command]
pub fn character_remove(state: State<AppState>, id: String) -> Result<(), String> {
    check_id(&id)?;
    let _guard = LIBRARY.lock();
    if id == BUILTIN_ID {
        return Err("内置角色不能删除".into());
    }
    if state.config.get().active_character_id == id {
        return Err("请先切换回内置角色".into());
    }
    let from = library_dir(&state.paths.data_dir).join(&id);
    if !from.exists() {
        return Err("角色不存在".into());
    }
    let trash = library_dir(&state.paths.data_dir)
        .join(".trash")
        .join(format!("{}-{}", id, chrono::Utc::now().timestamp_millis()));
    fs::create_dir_all(trash.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::rename(&from, trash).map_err(|e| format!("无法移除角色: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn character_relink(
    app: AppHandle,
    id: String,
    path: String,
    entry: String,
) -> Result<CharacterView, String> {
    if id == BUILTIN_ID {
        return Err("内置角色不需要重新关联".into());
    }
    let root = picked_root(&path)?;
    let state = app.state::<AppState>();
    let data = state.paths.data_dir.clone();
    let active = state.config.get().active_character_id;
    tauri::async_runtime::spawn_blocking(move || relink(&data, &id, &root, &entry, &active))
        .await
        .map_err(|e| e.to_string())?
}

fn relink(data: &str, id: &str, root: &Path, entry: &str, active: &str) -> Result<CharacterView, String> {
    load_profile(data, id)?;
    let staged = stage(data, root, entry)?;
    let tmp = library_dir(data).join(".tmp").join(&staged.token);
    let _guard = LIBRARY.lock();
    let result = (|| {
        let mut profile = load_profile(data, id)?;
        let dest = library_dir(data).join(id).join("model");
        let old = tmp.join("old");
        if dest.exists() {
            fs::rename(&dest, &old).map_err(|e| e.to_string())?;
        }
        if let Err(err) = fs::rename(tmp.join("model"), &dest) {
            let _ = fs::rename(&old, &dest);
            return Err(format!("无法保存角色: {err}"));
        }
        let (motions, faces, missing) = infer_mapping(&dest, &staged.report.entry);
        profile.model_entry = staged.report.entry.clone();
        profile.motions = motions;
        profile.faces = faces;
        save_profile(data, &profile)?;
        let mut view = view_of(data, &profile, active);
        view.missing_optional = missing;
        Ok(view)
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}
