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
}

pub fn encode(db: &Connection, settings: Settings) -> Result<Vec<u8>, String> {
    let archive = read(db, settings).map_err(|e| e.to_string())?;
    serde_json::to_vec(&archive).map_err(|e| e.to_string())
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
    })
}

pub fn decode(raw: &str) -> Result<Archive, String> {
    let archive: Archive = serde_json::from_str(raw).map_err(|e| format!("无法解析备份：{e}"))?;
    if archive.format != "pet3d-v1" || archive.settings.schema_version != 1 {
        return Err("备份版本不受支持".into());
    }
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
    tx.commit()
}
