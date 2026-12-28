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
    pub break_gate: Mutex<()>,
    pub mask_session: Mutex<Option<(std::time::Instant,bool)>>,
    pub pet_health: Mutex<crate::pet_health::Health>,
    pub fallback_notified: Mutex<bool>,
    pub backup: crate::backup::Coordinator,
}

impl AppState {
    pub fn reminder_status(&self) -> crate::reminder::ReminderStatus {
        let mut status = self.reminder.status(&self.config);
        if self.mask_session.lock().is_some() {
            status.resting = true;
            status.next_at = None;
            status.running = false;
            status.pause_reason = Some("resting".into());
        }
        status
    }

    pub fn new(paths: AppPaths, config: Arc<ConfigStore>, db: Connection) -> Self {
        Self {
            paths,
            config,
            db: Mutex::new(db),
            reminder: Arc::new(ReminderEngine::new()),
            hit_area: RwLock::new(HitArea::default()),
            force_cursor: RwLock::new(None),
            break_gate: Mutex::new(()),
            mask_session: Mutex::new(None),
            pet_health: Mutex::default(),
            fallback_notified: Mutex::new(false),
            backup: Default::default(),
        }
    }
}
