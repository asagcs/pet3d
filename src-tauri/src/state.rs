use crate::config::ConfigStore;
use crate::paths::AppPaths;
use crate::reminder::ReminderEngine;
use parking_lot::{Mutex, RwLock};
use rusqlite::Connection;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Default)]
pub struct HitArea {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
}

pub struct AppState {
    pub paths: AppPaths,
    pub config: Arc<ConfigStore>,
    pub db: Mutex<Connection>,
    pub reminder: Arc<ReminderEngine>,
    pub hit_area: RwLock<HitArea>,
    pub force_cursor: RwLock<Option<bool>>,
    pub mask_allow_close: Mutex<bool>,
    pub fallback_notified: Mutex<bool>,
}

impl AppState {
    pub fn new(paths: AppPaths, config: Arc<ConfigStore>, db: Connection) -> Self {
        Self {
            paths,
            config,
            db: Mutex::new(db),
            reminder: Arc::new(ReminderEngine::new()),
            hit_area: RwLock::new(HitArea::default()),
            force_cursor: RwLock::new(None),
            mask_allow_close: Mutex::new(false),
            fallback_notified: Mutex::new(false),
        }
    }
}
