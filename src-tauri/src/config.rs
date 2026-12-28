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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSettings {
    pub mask_on_remind: bool,
    pub require_hold_to_skip: bool,
    pub mask_all_displays: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetPosition {
    pub x: Option<i32>,
    pub y: Option<i32>,
}

fn default_on() -> bool {
    true
}

fn default_render_mode() -> String {
    "live2d".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetSettings {
    #[serde(default = "default_render_mode")]
    pub render_mode: String,
    pub scale: f64,
    pub position: PetPosition,
    pub always_on_top: bool,
    pub click_through: bool,
    pub frame_mode: bool,
    pub bubble_enabled: bool,
    #[serde(default = "default_on")]
    pub flirty_dialogue: bool,
    pub max_fps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettings {
    pub auto_start: bool,
    pub start_minimized: bool,
    pub first_run_done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub reminder: ReminderSettings,
    pub lock: LockSettings,
    pub pet: PetSettings,
    pub system: SystemSettings,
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
            },
            lock: LockSettings {
                mask_on_remind: false,
                require_hold_to_skip: true,
                mask_all_displays: true,
            },
            pet: PetSettings {
                render_mode: default_render_mode(),
                scale: 1.0,
                position: PetPosition { x: None, y: None },
                always_on_top: true,
                click_through: true,
                frame_mode: false,
                bubble_enabled: true,
                flirty_dialogue: true,
                max_fps: 60,
            },
            system: SystemSettings {
                auto_start: false,
                start_minimized: false,
                first_run_done: false,
            },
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
        let settings = match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str(&raw) {
                Ok(settings) => settings,
                Err(err) => {
                    let recovery = path.with_extension(format!(
                        "invalid-{}.json",
                        chrono::Utc::now().timestamp_millis()
                    ));
                    fs::copy(&path, &recovery).map_err(|e| format!("损坏设置备份失败: {e}"))?;
                    log::warn!("设置解析失败，原文件已备份到 {:?}: {}", recovery, err);
                    Settings::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(err) => return Err(format!("读取设置失败: {err}")),
        };

        let store = Arc::new(Self {
            path,
            settings: Mutex::new(settings),
            dirty_at: Mutex::new(None),
        });
        store.persist()?;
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
        next.pet.scale = next.pet.scale.clamp(0.6, 1.6);
        if next.pet.render_mode != "live2d" && next.pet.render_mode != "3d" {
            next.pet.render_mode = default_render_mode();
        }
        if ![30, 60].contains(&next.pet.max_fps) {
            next.pet.max_fps = 60;
        }
        *settings = next.clone();
        *self.dirty_at.lock() = Some(Instant::now());
        Ok(next)
    }

    pub fn set_position(&self, x: i32, y: i32) {
        let mut s = self.settings.lock();
        s.pet.position.x = Some(x);
        s.pet.position.y = Some(y);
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
        fs::write(&tmp, raw)
            .and_then(|_| fs::rename(&tmp, &self.path))
            .map_err(|e| format!("无法写入设置: {e}"))?;
        *self.dirty_at.lock() = None;
        Ok(())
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
