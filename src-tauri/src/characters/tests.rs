use super::validate::{inspect_model, scan_entries, MAX_TEXTURE};
use super::*;
use crate::config::{ConfigStore, Settings};
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pet3d-char-{}-{}-{}",
        name,
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_png(path: &PathBuf, w: u32, h: u32) {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&w.to_be_bytes());
    bytes.extend_from_slice(&h.to_be_bytes());
    bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn sample_model(root: &PathBuf, folder: &str, model: &str) {
    let dir = root.join(folder);
    fs::create_dir_all(dir.join("tex")).unwrap();
    fs::write(dir.join("hero.moc3"), b"moc").unwrap();
    write_png(&dir.join("tex").join("a.png"), 64, 64);
    fs::write(
        dir.join(model),
        r#"{
          "Version": 3,
          "FileReferences": {
            "Moc": "hero.moc3",
            "Textures": ["tex/a.png"]
          }
        }"#,
    )
    .unwrap();
}

#[test]
fn scan_accepts_chinese_spaces_and_lists_multiple_entries() {
    let root = temp_dir("角色 库");
    sample_model(&root, "春 日", "a.model3.json");
    sample_model(&root, "夏日", "b.model3.json");
    let entries = scan_entries(&root).unwrap();
    assert_eq!(entries.len(), 2);
    let report = inspect_model(&root, &entries[0].relative).unwrap();
    assert!(report.missing_optional.iter().any(|item| item == "表情"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn inspect_rejects_escape_missing_texture_and_oversize() {
    let root = temp_dir("bad");
    sample_model(&root, "ok", "a.model3.json");
    assert!(inspect_model(&root, "../secret.model3.json").is_err());
    assert!(inspect_model(&root, "C:/Windows/a.model3.json").is_err());
    fs::remove_file(root.join("ok").join("tex").join("a.png")).unwrap();
    assert!(inspect_model(&root, "ok/a.model3.json").unwrap_err().contains("缺少文件"));
    sample_model(&root, "big", "a.model3.json");
    write_png(&root.join("big").join("tex").join("a.png"), MAX_TEXTURE + 1, 8);
    assert!(inspect_model(&root, "big/a.model3.json").unwrap_err().contains("纹理边长"));
    fs::write(root.join("ok").join("a.model3.json"), "{broken").unwrap();
    assert!(inspect_model(&root, "ok/a.model3.json").unwrap_err().contains("损坏"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn bootstrap_maps_old_prefs_once_and_keeps_later_changes() {
    let data = temp_dir("data");
    let settings_path = data.join("settings.json");
    let store = ConfigStore::load(settings_path).unwrap();
    store
        .patch(serde_json::json!({ "pet": { "scale": 1.2, "opacity": 0.8, "personality": "gentle" } }))
        .unwrap();
    bootstrap(data.to_str().unwrap(), &store).unwrap();
    let first = load_profile(data.to_str().unwrap(), BUILTIN_ID).unwrap();
    assert_eq!(first.scale, 1.2);
    assert_eq!(first.personality, "gentle");
    store
        .patch(serde_json::json!({ "pet": { "scale": 0.9 } }))
        .unwrap();
    bootstrap(data.to_str().unwrap(), &store).unwrap();
    let again = load_profile(data.to_str().unwrap(), BUILTIN_ID).unwrap();
    assert_eq!(again.scale, 1.2);
    assert_eq!(store.get().pet.scale, 1.2);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn restore_keeps_prefs_when_model_files_are_absent() {
    let data = temp_dir("restore");
    let store = ConfigStore::load(data.join("settings.json")).unwrap();
    bootstrap(data.to_str().unwrap(), &store).unwrap();
    restore_backup(
        data.to_str().unwrap(),
        &[CharacterBackup {
            id: "guest".into(),
            name: "旅人".into(),
            builtin: false,
            model_entry: "a.model3.json".into(),
            scale: 1.1,
            opacity: 0.7,
            personality: "proud".into(),
            flirty_dialogue: false,
        }],
        &store,
    )
    .unwrap();
    let guest = load_profile(data.to_str().unwrap(), "guest").unwrap();
    assert_eq!(guest.name, "旅人");
    assert_eq!(guest.personality, "proud");
    assert!(!model_ready(data.to_str().unwrap(), &guest));
    assert_eq!(store.get().active_character_id, BUILTIN_ID);
    let _ = Settings::default();
    let _ = fs::remove_dir_all(data);
}

#[test]
fn protocol_rejects_escape_and_serves_managed_file() {
    let data = temp_dir("serve");
    let model = data.join("characters").join("guest").join("model");
    fs::create_dir_all(&model).unwrap();
    fs::write(model.join("a.model3.json"), b"{}").unwrap();
    let ok = serve(data.to_str().unwrap(), "/guest/a.model3.json");
    assert_eq!(ok.status(), 200);
    let denied = serve(data.to_str().unwrap(), "/guest/../settings.json");
    assert_eq!(denied.status(), 403);
    assert_eq!(serve(data.to_str().unwrap(), "/tmp/../settings.json").status(), 403);
    assert_eq!(serve(data.to_str().unwrap(), "/guest/run.exe").status(), 403);
    assert_eq!(serve(data.to_str().unwrap(), "/guest/%中.json").status(), 404);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn ids_and_unpicked_folders_are_rejected() {
    let data = temp_dir("ids");
    let dir = data.to_str().unwrap();
    for bad in ["", "..", "../x", "C:\\x", "a/b", ".tmp", "tmp"] {
        assert!(!valid_id(bad));
        assert!(load_profile(dir, bad).is_err());
    }
    assert!(picked_root(dir).is_err());
    let item = CharacterBackup { id: "guest".into(), model_entry: "../../x.model3.json".into(), ..Default::default() };
    assert!(validate_backup(&[item], BUILTIN_ID).is_err());
    assert!(validate_backup(&[], "../x").is_err());
    let _ = fs::remove_dir_all(data);
}

#[test]
fn staged_copy_drops_missing_optional_files_and_relink_replaces() {
    let root = temp_dir("stage");
    sample_model(&root, "春 日", "a.model3.json");
    let model = root.join("春 日").join("a.model3.json");
    fs::write(&model, r#"{"Version":3,"FileReferences":{"Moc":"hero.moc3","Textures":["tex/a.png"],
        "Physics":"gone.physics3.json","Motions":{"Idle":[{"File":"gone.motion3.json"}]}}}"#).unwrap();
    let data = temp_dir("stage-data");
    let dir = data.to_str().unwrap();
    let staged = stage(dir, &root, "春 日/a.model3.json").unwrap();
    assert!(!staged.model_url.contains(' '));
    let copied = fs::read_to_string(data.join("characters/.tmp").join(&staged.token).join("model/春 日/a.model3.json")).unwrap();
    assert!(!copied.contains("gone"));
    let url = staged.model_url.trim_start_matches("http://petchar.localhost");
    assert_eq!(serve(dir, url).status(), 200);

    let store = ConfigStore::load(data.join("settings.json")).unwrap();
    bootstrap(dir, &store).unwrap();
    let item = CharacterBackup { id: "guest".into(), name: "旅人".into(), model_entry: "old.model3.json".into(), scale: 1.0, opacity: 1.0, ..Default::default() };
    assert_eq!(missing_models(dir, std::slice::from_ref(&item)), vec!["旅人".to_string()]);
    restore_backup(dir, std::slice::from_ref(&item), &store).unwrap();
    let view = relink(dir, "guest", &root, "春 日/a.model3.json", BUILTIN_ID).unwrap();
    assert!(!view.needs_relink);
    assert!(missing_models(dir, &[CharacterBackup { model_entry: "春 日/a.model3.json".into(), ..item }]).is_empty());
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn oversized_jpeg_is_rejected() {
    let root = temp_dir("jpeg");
    let path = root.join("a.jpg");
    fs::write(&path, [0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x10, 0x40, 0x00, 0, 0]).unwrap();
    fs::write(root.join("a.moc3"), b"moc").unwrap();
    fs::write(root.join("a.model3.json"), r#"{"FileReferences":{"Moc":"a.moc3","Textures":["a.jpg"]}}"#).unwrap();
    assert!(inspect_model(&root, "a.model3.json").unwrap_err().contains("纹理边长"));
    let _ = fs::remove_dir_all(root);
}
