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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetSettings {
    pub scale: f64,
    pub position: PetPosition,
    pub always_on_top: bool,
    pub click_through: bool,
    pub frame_mode: bool,
    pub bubble_enabled: bool,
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
                scale: 1.0,
                position: PetPosition { x: None, y: None },
                always_on_top: true,
                click_through: true,
                frame_mode: false,
                bubble_enabled: true,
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
    pub fn load(path: PathBuf) -> Arc<Self> {
        let settings = if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|e| {
                    log::error!("settings.json 解析失败，使用默认: {}", e);
                    Settings::default()
                }),
                Err(e) => {
                    log::error!("读取 settings.json 失败: {}", e);
                    Settings::default()
                }
            }
        } else {
            Settings::default()
        };

        let store = Arc::new(Self {
            path,
            settings: Mutex::new(settings),
            dirty_at: Mutex::new(None),
        });
        store.flush_now();
        store
    }

    pub fn get(&self) -> Settings {
        self.settings.lock().clone()
    }

    pub fn patch(&self, patch: Value) -> Result<Settings, String> {
        let mut current = serde_json::to_value(self.settings.lock().clone())
            .map_err(|e| format!("SETTINGS_SER: {}", e))?;
        deep_merge(&mut current, &patch);
        let next: Settings = serde_json::from_value(current)
            .map_err(|e| format!("SETTINGS_INVALID: 设置项无效 - {}", e))?;
        // 约束范围
        let mut next = next;
        next.reminder.interval_minutes = next.reminder.interval_minutes.clamp(5, 180);
        next.reminder.duration_seconds = next.reminder.duration_seconds.clamp(10, 600);
        next.pet.scale = next.pet.scale.clamp(0.6, 1.6);
        if ![30, 60].contains(&next.pet.max_fps) {
            next.pet.max_fps = 60;
        }
        *self.settings.lock() = next.clone();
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
        let settings = self.settings.lock().clone();
        let tmp = self.path.with_extension("json.tmp");
        match serde_json::to_string_pretty(&settings) {
            Ok(raw) => {
                if let Err(e) = fs::write(&tmp, raw) {
                    log::error!("写入 settings 临时文件失败: {}", e);
                    return;
                }
                if let Err(e) = fs::rename(&tmp, &self.path) {
                    log::error!("原子替换 settings.json 失败: {}", e);
                } else {
                    *self.dirty_at.lock() = None;
                }
            }
            Err(e) => log::error!("序列化 settings 失败: {}", e),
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
