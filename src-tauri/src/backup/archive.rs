use crate::{
    config::Settings,
    db::{
        task_repo::{self, Task},
        task_time,
    },
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Entry {
    task: Task,
    notified: bool,
}

#[derive(Serialize, Deserialize)]
struct Reminder {
    at: String,
    action: String,
    duration: Option<i64>,
}

#[derive(Serialize, Deserialize)]
pub struct Archive {
    format: String,
    pub settings: Settings,
    tasks: Vec<Entry>,
    reminders: Vec<Reminder>,
    #[serde(default)]
    pub characters: Vec<crate::characters::CharacterBackup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    achievements: Option<crate::achievements::Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub app_version: String,
    pub created_at: String,
    pub kind: String,
    pub db_schema: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub tasks: usize,
    pub reminders: usize,
    pub achievements: usize,
    pub characters: usize,
}

pub const MAX_BYTES: usize = 64 * 1024 * 1024;

impl Archive {
    pub fn counts(&self) -> Counts {
        Counts {
            tasks: self.tasks.len(),
            reminders: self.reminders.len(),
            achievements: self.achievements.as_ref().map_or(0, |a| a.unlocks.len()),
            characters: self.characters.len(),
        }
    }

    pub fn is_blank(&self) -> bool {
        self.tasks.is_empty()
            && self.reminders.is_empty()
            && self.characters.iter().all(|c| c.id == crate::characters::BUILTIN_ID)
    }

    pub fn stamp(&mut self, kind: &str) {
        self.meta = Some(Meta {
            app_version: env!("CARGO_PKG_VERSION").into(),
            created_at: chrono::Local::now().to_rfc3339(),
            kind: kind.into(),
            db_schema: crate::db::schema::SCHEMA_VERSION,
        });
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
}

pub fn capture(
    db: &Connection,
    settings: Settings,
    characters: Vec<crate::characters::CharacterBackup>,
) -> Result<Archive, String> {
    let mut archive = read(db, settings).map_err(|e| e.to_string())?;
    archive.characters = characters;
    Ok(archive)
}

/// Prove the archive can be applied before touching live data.
pub fn preflight(archive: &Archive) -> Result<(), String> {
    if archive.settings.reminder.work_hours.enabled {
        archive
            .settings
            .reminder
            .work_hours
            .validate()
            .map_err(|e| format!("备份中的工作时间无效：{e}"))?;
    }
    let scratch = Connection::open_in_memory().map_err(|e| e.to_string())?;
    crate::db::schema::migrate(&scratch)?;
    replace(&scratch, archive).map_err(|e| format!("备份无法导入：{e}"))
}

#[cfg(test)]
pub fn encode(db: &Connection, settings: Settings) -> Result<Vec<u8>, String> {
    capture(db, settings, Vec::new())?.to_bytes()
}

fn read(db: &Connection, settings: Settings) -> rusqlite::Result<Archive> {
    let mut stmt = db.prepare(&format!(
        "SELECT {},notified FROM tasks ORDER BY id",
        task_repo::COLS
    ))?;
    let tasks = stmt
        .query_map([], |row| {
            Ok(Entry {
                task: task_repo::map_task(row)?,
                notified: row.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = db.prepare("SELECT fired_at,action,duration_s FROM reminder_log ORDER BY id")?;
    let reminders = stmt
        .query_map([], |row| {
            Ok(Reminder {
                at: row.get(0)?,
                action: row.get(1)?,
                duration: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Archive {
        format: "pet3d-v1".into(),
        settings,
        tasks,
        reminders,
        characters: Vec::new(),
        achievements: Some(crate::achievements::snapshot(db)?),
        meta: None,
    })
}

pub fn decode(raw: &str) -> Result<Archive, String> {
    if raw.len() > MAX_BYTES {
        return Err("备份文件过大".into());
    }
    #[derive(Deserialize)]
    struct Header {
        format: Option<String>,
    }
    let header: Header = serde_json::from_str(raw)
        .map_err(|e| format!("无法解析备份：文件已损坏或不完整（第 {} 行）", e.line()))?;
    match header.format.as_deref() {
        Some("pet3d-v1") => {}
        Some(other) if other.starts_with("pet3d-") => return Err("备份版本不受支持，请使用更新版本的桌宠".into()),
        _ => return Err("请选择桌宠导出的 JSON 备份".into()),
    }
    let archive: Archive = serde_json::from_str(raw).map_err(|e| format!("无法解析备份：{e}"))?;
    if archive.format != "pet3d-v1"
        || archive.settings.schema_version != 1
        || archive.meta.as_ref().is_some_and(|m| m.db_schema > crate::db::schema::SCHEMA_VERSION)
    {
        return Err("备份版本不受支持".into());
    }
    crate::characters::validate_backup(&archive.characters, &archive.settings.active_character_id)?;
    for entry in &archive.tasks {
        let t = &entry.task;
        if t.id <= 0
            || t.id > 9007199254740991
            || t.title.trim().is_empty()
            || !(0..=2).contains(&t.priority)
            || !matches!(t.status, 0 | 1)
            || (t.status == 1) != t.completed_at.is_some()
        {
            return Err("备份中的待办数据无效".into());
        }
        task_time::validate(t.due_at.as_deref(), &t.recurrence)?;
    }
    for log in &archive.reminders {
        if !matches!(
            log.action.as_str(),
            "shown" | "acked" | "skipped" | "snoozed" | "completed"
        ) || chrono::DateTime::parse_from_rfc3339(&log.at).is_err()
        {
            return Err("备份中的休息记录无效".into());
        }
    }
    if let Some(snapshot) = &archive.achievements {
        crate::achievements::validate(
            snapshot,
            archive.reminders.iter().filter(|r| r.action == "acked").map(|r| r.at.as_str()),
        )?;
    }
    Ok(archive)
}

pub fn replace(db: &Connection, archive: &Archive) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("DELETE FROM tasks; DELETE FROM reminder_log;")?;
    for entry in &archive.tasks {
        let t = &entry.task;
        tx.execute(
            "INSERT INTO tasks(id,title,note,status,priority,due_at,sort_order,created_at,
            updated_at,completed_at,deleted_at,recurrence,notified)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                t.id,
                t.title,
                t.note,
                t.status,
                t.priority,
                t.due_at,
                t.sort_order,
                t.created_at,
                t.updated_at,
                t.completed_at,
                t.deleted_at,
                t.recurrence,
                entry.notified
            ],
        )?;
    }
    for log in &archive.reminders {
        tx.execute(
            "INSERT INTO reminder_log(fired_at,action,duration_s) VALUES(?,?,?)",
            params![log.at, log.action, log.duration],
        )?;
    }
    crate::achievements::restore(&tx, archive.achievements.as_ref())?;
    tx.commit()
}
