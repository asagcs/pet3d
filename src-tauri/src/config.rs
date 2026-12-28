use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSettings {
    #[serde(default = "default_on")]
    pub detect_idle: bool,
    #[serde(default = "default_on")]
    pub quiet_fullscreen: bool,
    #[serde(default = "default_on")]
    pub advance_notice: bool,
    pub enabled: bool,
    pub interval_minutes: u32,
    pub duration_seconds: u32,
    pub snooze_minutes: u32,
    pub sound: bool,
    pub system_notify: bool,
    #[serde(default)]
    pub work_hours: crate::reminder::work_hours::WorkHours,
    #[serde(default)]
    pub follow_up_notice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSettings {
    pub mask_on_remind: bool,
    pub require_hold_to_skip: bool,
    pub mask_all_displays: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PetPosition {
    pub x: Option<i32>,
    pub y: Option<i32>,
    #[serde(default)]
    pub monitor: Option<String>,
    #[serde(default)]
    pub rx: Option<f64>,
    #[serde(default)]
    pub ry: Option<f64>,
    #[serde(default)]
    pub physical: bool,
}

fn default_on() -> bool {
    true
}

fn default_opacity() -> f64 {
    1.0
}

pub fn clamp_opacity(value: f64) -> f64 {
    if !value.is_finite() {
        1.0
    } else {
        (value.clamp(0.30, 1.00) * 20.0).round() / 20.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatSettings {
    pub start: u8,
    pub end: u8,
    pub interval: u16,
    pub greetings_only: bool,
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self { start: 6, end: 23, interval: 20, greetings_only: false }
    }
}

impl ChatSettings {
    fn normalize(&mut self) {
        self.start = self.start.min(23);
        self.end = self.end.min(23);
        if ![10, 20, 30, 60, 120].contains(&self.interval) {
            self.interval = 20;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetSettings {
    pub scale: f64,
    pub position: PetPosition,
    pub always_on_top: bool,
    pub click_through: bool,
    pub frame_mode: bool,
    pub bubble_enabled: bool,
    #[serde(default = "default_on")]
    pub flirty_dialogue: bool,
    #[serde(default)]
    pub dodge: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub position_locked: bool,
    #[serde(default = "default_on")]
    pub hover_menu: bool,
    #[serde(default = "default_on")]
    pub small_talk: bool,
    #[serde(default)]
    pub chat: ChatSettings,
    #[serde(default)]
    pub personality: String,
    pub max_fps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettings {
    pub auto_start: bool,
    pub start_minimized: bool,
    pub first_run_done: bool,
    #[serde(default = "default_on")]
    pub auto_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub reminder: ReminderSettings,
    pub lock: LockSettings,
    pub pet: PetSettings,
    pub system: SystemSettings,
    #[serde(default = "default_character_id")]
    pub active_character_id: String,
}

fn default_character_id() -> String {
    "builtin-mao".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            reminder: ReminderSettings {
                detect_idle: true,
                quiet_fullscreen: true,
                advance_notice: true,
                enabled: true,
                interval_minutes: 40,
                duration_seconds: 60,
                snooze_minutes: 10,
                sound: true,
                system_notify: true,
                work_hours: crate::reminder::work_hours::WorkHours::default(),
                follow_up_notice: false,
            },
            lock: LockSettings {
                mask_on_remind: false,
                require_hold_to_skip: true,
                mask_all_displays: true,
            },
            pet: PetSettings {
                scale: 1.0,
                position: PetPosition::default(),
                always_on_top: true,
                click_through: true,
                frame_mode: false,
                bubble_enabled: true,
                flirty_dialogue: true,
                dodge: false,
                opacity: 1.0,
                position_locked: false,
                hover_menu: true,
                small_talk: true,
                chat: ChatSettings::default(),
                personality: String::new(),
                max_fps: 60,
            },
            system: SystemSettings {
                auto_start: false,
                start_minimized: false,
                first_run_done: false,
                auto_backup: true,
            },
            active_character_id: default_character_id(),
        }
    }
}

pub struct ConfigStore {
    path: PathBuf,
    settings: Mutex<Settings>,
    dirty_at: Mutex<Option<Instant>>,
}

impl ConfigStore {
    pub fn load(path: PathBuf) -> Result<Arc<Self>, String> {
        let mut settings: Settings = match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str(&raw) {
                Ok(settings) => settings,
                Err(err) => {
                    let recovery = path.with_extension(format!(
                        "invalid-{}.json",
                        chrono::Utc::now().timestamp_millis()
                    ));
                    fs::copy(&path, &recovery).map_err(|e| format!("损坏设置备份失败: {e}"))?;
                    log::warn!(
                        "设置解析失败，原文件已备份为 {}（第 {} 行）",
                        recovery.file_name().unwrap_or_default().to_string_lossy(),
                        err.line()
                    );
                    Settings::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(err) => return Err(format!("读取设置失败: {err}")),
        };

        settings.normalize();
        if settings.schema_version > 1 {
            log::warn!(
                "设置格式版本 {} 高于当前支持的 1，已保留原文件并仅应用可识别字段",
                settings.schema_version
            );
        }
        let schema_version = settings.schema_version;
        let store = Arc::new(Self {
            path,
            settings: Mutex::new(settings),
            dirty_at: Mutex::new(None),
        });
        if schema_version <= 1 {
            store.persist()?;
        }
        Ok(store)
    }

    pub fn get(&self) -> Settings {
        self.settings.lock().clone()
    }

    pub fn patch(&self, patch: Value) -> Result<Settings, String> {
        let mut settings = self.settings.lock();
        let mut current =
            serde_json::to_value(&*settings).map_err(|e| format!("SETTINGS_SER: {}", e))?;
        deep_merge(&mut current, &patch);
        let next: Settings = serde_json::from_value(current)
            .map_err(|e| format!("SETTINGS_INVALID: 设置项无效 - {}", e))?;
        // 约束范围
        let mut next = next;
        next.reminder.interval_minutes = next.reminder.interval_minutes.clamp(5, 180);
        next.reminder.duration_seconds = next.reminder.duration_seconds.clamp(10, 600);
        if next.reminder.work_hours.enabled {
            next.reminder
                .work_hours
                .validate()
                .map_err(|e| format!("SETTINGS_INVALID: {e}"))?;
        }
        next.normalize();
        *settings = next.clone();
        *self.dirty_at.lock() = Some(Instant::now());
        Ok(next)
    }

    pub fn set_anchor(&self, position: PetPosition) {
        let mut s = self.settings.lock();
        s.pet.position = position;
        *self.dirty_at.lock() = Some(Instant::now());
    }

    pub fn set_scale(&self, scale: f64) {
        let mut s = self.settings.lock();
        s.pet.scale = scale.clamp(0.6, 1.6);
        *self.dirty_at.lock() = Some(Instant::now());
    }

    pub fn maybe_flush(&self) {
        let dirty = *self.dirty_at.lock();
        if let Some(at) = dirty {
            if at.elapsed() >= Duration::from_millis(500) {
                self.flush_now();
            }
        }
    }

    pub fn flush_now(&self) {
        if let Err(err) = self.persist() {
            log::error!("保存设置失败: {err}");
        }
    }

    pub fn persist(&self) -> Result<(), String> {
        let settings = self.settings.lock();
        let tmp = self.path.with_extension("json.tmp");
        let raw = serde_json::to_vec_pretty(&*settings).map_err(|e| e.to_string())?;
        crate::backup::write_atomic(&self.path, &tmp, &raw).map_err(|e| format!("无法写入设置: {e}"))?;
        *self.dirty_at.lock() = None;
        Ok(())
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        self.reminder.interval_minutes = self.reminder.interval_minutes.clamp(5, 180);
        self.reminder.duration_seconds = self.reminder.duration_seconds.clamp(10, 600);
        self.pet.chat.normalize();
        self.pet.scale = self.pet.scale.clamp(0.6, 1.6);
        self.pet.opacity = clamp_opacity(self.pet.opacity);
        if ![30, 60].contains(&self.pet.max_fps) {
            self.pet.max_fps = 60;
        }
        if let Some(rx) = self.pet.position.rx {
            self.pet.position.rx = Some(rx.clamp(0.0, 1.0));
        }
        if let Some(ry) = self.pet.position.ry {
            self.pet.position.ry = Some(ry.clamp(0.0, 1.0));
        }
        if self.reminder.work_hours.enabled {
            if let Err(err) = self.reminder.work_hours.validate() {
                log::warn!("工作时间无效，已关闭工作限制: {err}");
                self.reminder.work_hours.enabled = false;
            }
        }
        if self.active_character_id.trim().is_empty() {
            self.active_character_id = default_character_id();
        }
    }
}

fn deep_merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                deep_merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "pet3d-settings-{}-{}.json",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ))
    }

    #[test]
    fn old_settings_gain_defaults_without_losing_position() {
        let path = temp_path();
        std::fs::write(
            &path,
            r#"{
              "schemaVersion": 1,
              "reminder": {
                "enabled": true, "intervalMinutes": 40, "durationSeconds": 60,
                "snoozeMinutes": 10, "sound": true, "systemNotify": true
              },
              "lock": { "maskOnRemind": false, "requireHoldToSkip": true, "maskAllDisplays": true },
              "pet": {
                "scale": 1.0, "position": { "x": -120, "y": 40 },
                "alwaysOnTop": true, "clickThrough": true, "frameMode": false,
                "bubbleEnabled": true, "maxFps": 60
              },
              "system": { "autoStart": false, "startMinimized": false, "firstRunDone": true }
            }"#,
        )
        .unwrap();
        let store = ConfigStore::load(path.clone()).unwrap();
        let settings = store.get();
        assert_eq!(settings.pet.position.x, Some(-120));
        assert!(!settings.pet.position.physical);
        assert_eq!(settings.pet.opacity, 1.0);
        assert!(!settings.pet.position_locked);
        assert!(settings.system.auto_backup);
        let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn future_schema_keeps_known_fields() {
        let path = temp_path();
        let mut settings = Settings::default();
        settings.schema_version = 9;
        settings.pet.opacity = 0.45;
        settings.reminder.interval_minutes = 55;
        std::fs::write(&path, serde_json::to_vec_pretty(&settings).unwrap()).unwrap();
        let store = ConfigStore::load(path.clone()).unwrap();
        assert_eq!(store.get().schema_version, 9);
        assert_eq!(store.get().reminder.interval_minutes, 55);
        assert_eq!(store.get().pet.opacity, 0.45);
        let kept = std::fs::read_to_string(&path).unwrap();
        assert!(kept.contains("\"schemaVersion\": 9"));
        let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn opacity_and_lock_patch_are_clamped() {
        let path = temp_path();
        let store = ConfigStore::load(path.clone()).unwrap();
        let next = store
            .patch(serde_json::json!({ "pet": { "opacity": 0.12, "positionLocked": true } }))
            .unwrap();
        assert_eq!(next.pet.opacity, 0.30);
        assert!(next.pet.position_locked);
        let next = store
            .patch(serde_json::json!({ "pet": { "opacity": 0.83 } }))
            .unwrap();
        assert_eq!(next.pet.opacity, 0.85);
        let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        let _ = std::fs::remove_file(path);
    }
}
