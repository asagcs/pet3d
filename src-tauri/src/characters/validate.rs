use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const MAX_FILES: usize = 500;
pub const MAX_BYTES: u64 = 200 * 1024 * 1024;
pub const MAX_TEXTURE: u32 = 8192;

const ALLOWED_EXT: &[&str] = &[
    "json", "moc3", "png", "jpg", "jpeg",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    pub relative: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectReport {
    pub entry: String,
    pub name: String,
    pub files: usize,
    pub bytes: u64,
    pub missing_optional: Vec<String>,
    pub declared: Vec<String>,
}

pub fn allowed_ext(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ALLOWED_EXT.contains(&ext.as_str())
}

pub fn is_link(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE: u32 = 0x400;
        return meta.file_attributes() & REPARSE != 0;
    }
    #[cfg(not(windows))]
    false
}

pub fn safe_relative(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() {
        return Err("路径为空".into());
    }
    if trimmed.contains("://") || trimmed.starts_with("//") {
        return Err("不接受网络路径".into());
    }
    let path = PathBuf::from(&trimmed);
    if path.is_absolute() || trimmed.chars().nth(1) == Some(':') {
        return Err("不接受绝对路径".into());
    }
    if trimmed.contains(':') || trimmed.contains('\0') {
        return Err("路径包含无效字符".into());
    }
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => {
                let text = name.to_string_lossy();
                if text == "." || text == ".." {
                    return Err("路径越界".into());
                }
                clean.push(name);
            }
            Component::CurDir => {}
            _ => return Err("路径越界".into()),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err("路径为空".into());
    }
    Ok(clean)
}

fn under_root(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let joined = root.join(relative);
    if is_link(&joined) {
        return Err("拒绝链接或重解析点".into());
    }
    let root_canon = fs::canonicalize(root).map_err(|e| format!("无法读取目录: {e}"))?;
    if let Ok(canon) = fs::canonicalize(&joined) {
        if !canon.starts_with(&root_canon) {
            return Err("路径越界".into());
        }
        return Ok(canon);
    }
    if !joined.starts_with(root) {
        return Err("路径越界".into());
    }
    Ok(joined)
}

fn walk_models(dir: &Path, root: &Path, found: &mut Vec<ModelEntry>, files: &mut usize) -> Result<(), String> {
    if is_link(dir) {
        return Err("拒绝链接或重解析点".into());
    }
    for entry in fs::read_dir(dir).map_err(|e| format!("无法扫描目录: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        *files += 1;
        if *files > MAX_FILES {
            return Err(format!("文件数超过 {MAX_FILES}"));
        }
        if is_link(&path) {
            return Err("拒绝链接或重解析点".into());
        }
        if path.is_dir() {
            walk_models(&path, root, found, files)?;
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.to_ascii_lowercase().ends_with(".model3.json") {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| "路径越界".to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            found.push(ModelEntry {
                name: name.trim_end_matches(".model3.json").to_string(),
                relative,
            });
        }
    }
    Ok(())
}

pub fn scan_entries(root: &Path) -> Result<Vec<ModelEntry>, String> {
    if !root.is_dir() {
        return Err("请选择包含模型的文件夹".into());
    }
    if is_link(root) {
        return Err("拒绝链接或重解析点".into());
    }
    let mut found = Vec::new();
    let mut files = 0;
    walk_models(root, root, &mut found, &mut files)?;
    if found.is_empty() {
        return Err("未找到 .model3.json".into());
    }
    found.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(found)
}

fn collect_declared(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => {
            if looks_like_asset(text) {
                out.push(text.clone());
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_declared(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values() {
                collect_declared(item, out);
            }
        }
        _ => {}
    }
}

fn looks_like_asset(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ALLOWED_EXT.iter().any(|ext| lower.ends_with(&format!(".{ext}")))
        || lower.ends_with(".model3.json")
        || lower.ends_with(".motion3.json")
        || lower.ends_with(".exp3.json")
        || lower.ends_with(".physics3.json")
        || lower.ends_with(".pose3.json")
        || lower.ends_with(".cdi3.json")
}

fn png_size(path: &Path) -> Result<(u32, u32), String> {
    let bytes = fs::read(path).map_err(|e| format!("无法读取纹理: {e}"))?;
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("纹理损坏或不是 PNG".into());
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if width == 0 || height == 0 {
        return Err("纹理尺寸无效".into());
    }
    Ok((width, height))
}

fn jpeg_size(path: &Path) -> Result<(u32, u32), String> {
    let bytes = fs::read(path).map_err(|e| format!("无法读取纹理: {e}"))?;
    let bad = || "纹理损坏或不是 JPEG".to_string();
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(bad());
    }
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return Err(bad());
        }
        let marker = bytes[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if len < 2 {
            return Err(bad());
        }
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let frame = bytes.get(i + 5..i + 9).ok_or_else(bad)?;
            let h = u16::from_be_bytes([frame[0], frame[1]]) as u32;
            let w = u16::from_be_bytes([frame[2], frame[3]]) as u32;
            if w == 0 || h == 0 {
                return Err("纹理尺寸无效".into());
            }
            return Ok((w, h));
        }
        i += 2 + len;
    }
    Err(bad())
}

pub fn inspect_model(root: &Path, model_rel: &str) -> Result<InspectReport, String> {
    let relative = safe_relative(model_rel)?;
    let model_path = under_root(root, &relative)?;
    if !model_path.is_file() {
        return Err("缺少主文件 .model3.json".into());
    }
    if !relative.to_string_lossy().to_ascii_lowercase().ends_with(".model3.json") {
        return Err("主文件必须是 .model3.json".into());
    }
    if fs::metadata(&model_path).map(|m| m.len()).unwrap_or(0) > 4 * 1024 * 1024 {
        return Err("模型声明过大".into());
    }
    let raw = fs::read_to_string(&model_path).map_err(|e| format!("无法读取模型声明: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&raw).map_err(|_| "模型声明损坏".to_string())?;
    let refs = json
        .get("FileReferences")
        .ok_or_else(|| "模型声明缺少 FileReferences".to_string())?;
    let moc = refs
        .get("Moc")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "缺少 Moc".to_string())?;
    let textures = refs
        .get("Textures")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "缺少纹理列表".to_string())?;
    if textures.is_empty() {
        return Err("缺少纹理".into());
    }

    let model_dir = relative.parent().unwrap_or_else(|| Path::new(""));
    let mut declared = vec![relative.to_string_lossy().replace('\\', "/")];
    let mut nested = Vec::new();
    collect_declared(refs, &mut nested);
    nested.push(moc.to_string());
    for tex in textures {
        if let Some(name) = tex.as_str() {
            nested.push(name.to_string());
        }
    }

    let mut missing_optional = Vec::new();
    if refs.get("Expressions").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) {
        missing_optional.push("表情".into());
    }
    if refs.get("Motions").is_none() {
        missing_optional.push("动作".into());
    }
    if refs.get("Physics").is_none() {
        missing_optional.push("物理".into());
    }
    if refs.get("Pose").is_none() {
        missing_optional.push("姿势".into());
    }

    nested.sort();
    nested.dedup();
    if nested.len() > MAX_FILES {
        return Err(format!("文件数超过 {MAX_FILES}"));
    }
    let mut bytes = fs::metadata(&model_path).map(|m| m.len()).unwrap_or(0);
    for item in nested {
        let child = safe_relative(&item)?;
        let joined = if model_dir.as_os_str().is_empty() {
            child.clone()
        } else {
            model_dir.join(&child)
        };
        let path = under_root(root, &joined)?;
        if !path.is_file() {
            let label = joined.to_string_lossy().replace('\\', "/");
            if item == moc || textures.iter().any(|t| t.as_str() == Some(item.as_str())) {
                return Err(format!("缺少文件 {label}"));
            }
            missing_optional.push(label);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ALLOWED_EXT.contains(&ext.as_str()) {
            return Err(format!("不支持的资源类型 .{ext}"));
        }
        bytes += fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if bytes > MAX_BYTES {
            return Err("模型总体积超过 200 MiB".into());
        }
        let size = match ext.as_str() {
            "png" => Some(png_size(&path)?),
            "jpg" | "jpeg" => Some(jpeg_size(&path)?),
            _ => None,
        };
        if size.is_some_and(|(w, h)| w > MAX_TEXTURE || h > MAX_TEXTURE) {
            return Err(format!("纹理边长超过 {MAX_TEXTURE}"));
        }
        declared.push(joined.to_string_lossy().replace('\\', "/"));
    }
    declared.sort();
    declared.dedup();
    if declared.len() > MAX_FILES {
        return Err(format!("文件数超过 {MAX_FILES}"));
    }
    if bytes > MAX_BYTES {
        return Err("模型总体积超过 200 MiB".into());
    }
    Ok(InspectReport {
        entry: relative.to_string_lossy().replace('\\', "/"),
        name: model_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("角色")
            .trim_end_matches(".model3.json")
            .to_string(),
        files: declared.len(),
        bytes,
        missing_optional,
        declared,
    })
}

pub fn copy_declared(root: &Path, report: &InspectReport, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("无法创建角色目录: {e}"))?;
    for item in &report.declared {
        let relative = safe_relative(item)?;
        let from = under_root(root, &relative)?;
        let to = dest.join(&relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(&from, &to).map_err(|e| format!("复制失败: {e}"))?;
    }
    prune_missing(&dest.join(safe_relative(&report.entry)?))
}

/// Remove optional references whose files were not copied, so loading cannot stall on them.
fn prune_missing(model: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(model).map_err(|e| e.to_string())?;
    let mut json: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let dir = model.parent().unwrap_or_else(|| Path::new(""));
    let present = |value: Option<&serde_json::Value>| {
        value
            .and_then(|v| v.as_str())
            .and_then(|name| safe_relative(name).ok())
            .is_some_and(|rel| dir.join(rel).is_file())
    };
    let Some(refs) = json.get_mut("FileReferences").and_then(|v| v.as_object_mut()) else {
        return Ok(());
    };
    let before = refs.clone();
    for key in ["Physics", "Pose", "DisplayInfo", "UserData", "MotionSync"] {
        if refs.contains_key(key) && !present(refs.get(key)) {
            refs.remove(key);
        }
    }
    if let Some(list) = refs.get_mut("Expressions").and_then(|v| v.as_array_mut()) {
        list.retain(|item| present(item.get("File")));
    }
    if let Some(groups) = refs.get_mut("Motions").and_then(|v| v.as_object_mut()) {
        for list in groups.values_mut().filter_map(|v| v.as_array_mut()) {
            list.retain(|item| present(item.get("File")));
            for item in list.iter_mut().filter_map(|v| v.as_object_mut()) {
                if item.contains_key("Sound") && !present(item.get("Sound")) {
                    item.remove("Sound");
                }
            }
        }
        groups.retain(|_, list| list.as_array().is_some_and(|a| !a.is_empty()));
        if groups.is_empty() {
            refs.remove("Motions");
        }
    }
    if *refs != before {
        let bytes = serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(model, bytes).map_err(|e| format!("复制失败: {e}"))?;
    }
    Ok(())
}
