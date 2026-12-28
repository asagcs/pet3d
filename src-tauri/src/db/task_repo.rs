use super::task_time;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub note: String,
    pub status: i32,
    pub priority: i32,
    pub due_at: Option<String>,
    pub recurrence: String,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFilter {
    pub status: Option<i32>,
    pub keyword: Option<String>,
    pub include_deleted: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPatch {
    pub title: Option<String>,
    pub note: Option<String>,
    pub priority: Option<i32>,
    #[serde(default, deserialize_with = "explicit_due")]
    pub due_at: Option<Option<String>>,
    pub recurrence: Option<String>,
}

// Missing means keep the old date, explicit null clears it.
fn explicit_due<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

pub(crate) fn map_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        note: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        due_at: row.get(5)?,
        sort_order: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        completed_at: row.get(9)?,
        deleted_at: row.get(10)?,
        recurrence: row.get(11)?,
    })
}

pub(crate) const COLS: &str =
    "id, title, note, status, priority, due_at, sort_order, created_at, updated_at, completed_at, deleted_at, recurrence";

pub fn create(
    conn: &Connection,
    title: String,
    note: Option<String>,
    priority: Option<i32>,
    due_at: Option<String>,
    recurrence: String,
) -> Result<Task, String> {
    task_time::validate(due_at.as_deref(), &recurrence)?;
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("TASK_EMPTY: 标题不能为空".into());
    }
    let now = Utc::now().to_rfc3339();
    let note = note.unwrap_or_default();
    let priority = priority.unwrap_or(1).clamp(0, 2);
    let max_sort: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM tasks WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    conn.execute(
        "INSERT INTO tasks(title, note, status, priority, due_at, sort_order, created_at, updated_at, recurrence)
         VALUES(?1, ?2, 0, ?3, ?4, ?5, ?6, ?6, ?7)",
        params![title, note, priority, due_at, max_sort + 1, now, recurrence],
    )
    .map_err(|e| format!("DB_WRITE: {}", e))?;

    let id = conn.last_insert_rowid();
    get_by_id(conn, id)
}

pub fn get_by_id(conn: &Connection, id: i64) -> Result<Task, String> {
    conn.query_row(
        &format!("SELECT {} FROM tasks WHERE id = ?1", COLS),
        [id],
        map_task,
    )
    .map_err(|_| format!("TASK_NOT_FOUND: 任务不存在 ({})", id))
}

pub fn list(conn: &Connection, filter: TaskFilter) -> Result<Vec<Task>, String> {
    let include_deleted = filter.include_deleted.unwrap_or(false);
    let status = filter.status;
    let keyword = filter
        .keyword
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("%{}%", s.trim()));

    let sql = format!(
        "SELECT {} FROM tasks WHERE (?1 OR deleted_at IS NULL)
         AND (?2 IS NULL OR status = ?2)
         AND (?3 IS NULL OR title LIKE ?3)
         ORDER BY sort_order ASC, id ASC",
        COLS
    );

    let mut stmt = conn.prepare(&sql).map_err(|e| format!("DB_READ: {}", e))?;
    let rows = stmt
        .query_map(params![include_deleted, status, keyword], map_task)
        .map_err(|e| format!("DB_READ: {}", e))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("DB_READ: {}", e))?);
    }
    Ok(out)
}

pub fn update(conn: &Connection, id: i64, patch: TaskPatch) -> Result<Task, String> {
    let mut task = get_by_id(conn, id)?;
    if let Some(t) = patch.title {
        let t = t.trim().to_string();
        if t.is_empty() {
            return Err("TASK_EMPTY: 标题不能为空".into());
        }
        task.title = t;
    }
    if let Some(n) = patch.note {
        task.note = n;
    }
    if let Some(p) = patch.priority {
        task.priority = p.clamp(0, 2);
    }
    let changed_schedule = patch.recurrence.is_some() || patch.due_at.is_some();
    if let Some(due) = patch.due_at {
        task.due_at = due;
    }
    if let Some(rule) = patch.recurrence {
        task.recurrence = rule;
    }
    if changed_schedule {
        task_time::validate(task.due_at.as_deref(), &task.recurrence)?;
    }
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE tasks SET recurrence=?7, notified=CASE WHEN due_at IS ?4 THEN notified ELSE 0 END, title=?1, note=?2, priority=?3, due_at=?4, updated_at=?5 WHERE id=?6",
        params![task.title, task.note, task.priority, task.due_at, now, id, task.recurrence],
    )
    .map_err(|e| format!("DB_WRITE: {}", e))?;
    get_by_id(conn, id)
}

pub fn set_status(conn: &Connection, id: i64, status: i32) -> Result<Task, String> {
    if status != 0 && status != 1 {
        return Err("TASK_STATUS: 状态只能是 0 或 1".into());
    }
    let now = Utc::now().to_rfc3339();
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let old = get_by_id(&tx, id)?;
    if old.deleted_at.is_some() {
        return Err("待办已删除".into());
    }
    if old.status == status {
        return Ok(old);
    }
    if status == 1 && old.recurrence != "none" {
        let next = task_time::next(
            old.due_at.as_deref().ok_or("缺少提醒时间")?,
            &old.recurrence,
            chrono::Local::now().naive_local(),
        )?;
        create(
            &tx,
            old.title,
            Some(old.note),
            Some(old.priority),
            Some(next),
            old.recurrence,
        )?;
    }
    let completed_at = if status == 1 { Some(now.clone()) } else { None };
    tx.execute(
        "UPDATE tasks SET recurrence='none', status=?1, completed_at=?2, updated_at=?3 WHERE id=?4 AND deleted_at IS NULL",
        params![status, completed_at, now, id],
    )
    .map_err(|e| format!("DB_WRITE: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    get_by_id(conn, id)
}

pub fn soft_delete(conn: &Connection, id: i64) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    let n = conn
        .execute(
            "UPDATE tasks SET deleted_at=?1, updated_at=?1 WHERE id=?2",
            params![now, id],
        )
        .map_err(|e| format!("DB_WRITE: {}", e))?;
    if n == 0 {
        return Err(format!("TASK_NOT_FOUND: 任务不存在 ({})", id));
    }
    Ok(())
}

pub fn restore(conn: &Connection, id: i64) -> Result<Task, String> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE tasks SET deleted_at=NULL, updated_at=?1 WHERE id=?2",
        params![now, id],
    )
    .map_err(|e| format!("DB_WRITE: {}", e))?;
    get_by_id(conn, id)
}

pub fn reorder(conn: &Connection, ordered_ids: &[i64]) -> Result<(), String> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("DB_TX: {}", e))?;
    let now = Utc::now().to_rfc3339();
    for (i, id) in ordered_ids.iter().enumerate() {
        tx.execute(
            "UPDATE tasks SET sort_order=?1, updated_at=?2 WHERE id=?3",
            params![i as i32, now, id],
        )
        .map_err(|e| format!("DB_WRITE: {}", e))?;
    }
    tx.commit().map_err(|e| format!("DB_TX: {}", e))?;
    Ok(())
}

pub fn pending_count(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE status=0 AND deleted_at IS NULL",
        [],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

pub fn log_reminder(
    conn: &Connection,
    action: &str,
    duration_s: Option<i64>,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO reminder_log(fired_at, action, duration_s) VALUES(?1, ?2, ?3)",
        params![now, action, duration_s],
    )
    .map_err(|e| format!("DB_WRITE: {}", e))?;
    Ok(())
}

fn snapshot_before_migration(conn: &Connection, path: &str) -> Result<(), String> {
    let version: Option<i64> = conn
        .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| v.parse().ok());
    let Some(version) = version.filter(|v| *v < crate::db::schema::SCHEMA_VERSION) else {
        return Ok(());
    };
    let target = std::path::Path::new(path).with_file_name(format!("task.before-v{}.db", crate::db::schema::SCHEMA_VERSION));
    if target.exists() {
        return Ok(());
    }
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy()])
        .map_err(|e| format!("DB_MIGRATE: 无法保存 v{version} 迁移前快照 - {e}"))?;
    Ok(())
}

pub fn open_db(path: &str) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| format!("DB_OPEN: 无法打开数据库 - {}", e))?;
    conn.query_row("SELECT 1", [], |r| r.get::<_, i32>(0))
        .optional()
        .ok();
    snapshot_before_migration(&conn, path)?;
    crate::db::schema::migrate(&conn)?;
    Ok(conn)
}
