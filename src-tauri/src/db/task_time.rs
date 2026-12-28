use chrono::{Datelike, Duration, NaiveDateTime, Weekday};
use rusqlite::Connection;

pub const FORMAT: &str = "%Y-%m-%dT%H:%M";

fn parse(value: &str) -> Result<NaiveDateTime, String> {
    NaiveDateTime::parse_from_str(value, FORMAT).map_err(|_| "请选择有效的提醒时间".into())
}

pub fn validate(due: Option<&str>, rule: &str) -> Result<(), String> {
    if !matches!(rule, "none" | "daily" | "weekdays" | "weekly") {
        return Err("未知重复规则".into());
    }
    if let Some(value) = due {
        let date = parse(value)?;
        if date.format(FORMAT).to_string() != value {
            return Err("时间格式无效".into());
        }
        if rule == "weekdays" && weekend(date) {
            return Err("工作日任务的首次提醒请选择周一至周五".into());
        }
    } else if rule != "none" {
        return Err("重复任务需要提醒时间".into());
    }
    Ok(())
}

fn weekend(date: NaiveDateTime) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

// Keep local wall time and the original weekday even after missed occurrences.
pub fn next(due: &str, rule: &str, now: NaiveDateTime) -> Result<String, String> {
    let start = parse(due)?;
    let step = if rule == "weekly" { 7 } else { 1 };
    let periods = (now.signed_duration_since(start).num_days() / step + 1).max(1);
    let mut date = start
        .checked_add_signed(Duration::days(periods * step))
        .ok_or("日期超出范围")?;
    while rule == "weekdays" && weekend(date) {
        date = date
            .checked_add_signed(Duration::days(1))
            .ok_or("日期超出范围")?;
    }
    if date.year() > 9999 {
        return Err("日期超出范围".into());
    }
    Ok(date.format(FORMAT).to_string())
}

pub struct DueTask {
    pub id: i64,
    pub title: String,
    pub due: String,
}

pub fn due_tasks(db: &Connection, now: &str) -> rusqlite::Result<Vec<DueTask>> {
    let mut stmt = db.prepare(
        "SELECT id,title,due_at FROM tasks WHERE status=0 AND deleted_at IS NULL
        AND notified=0 AND due_at<=?1 ORDER BY due_at,id",
    )?;
    let rows = stmt.query_map([now], |row| {
        Ok(DueTask {
            id: row.get(0)?,
            title: row.get(1)?,
            due: row.get(2)?,
        })
    })?;
    rows.collect()
}

// A user may reschedule while the OS notification is being submitted.
pub fn mark_sent(db: &Connection, tasks: &[DueTask]) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    for task in tasks {
        tx.execute("UPDATE tasks SET notified=1 WHERE id=?1 AND due_at=?2 AND status=0 AND deleted_at IS NULL",
            rusqlite::params![task.id,task.due])?;
    }
    tx.commit()
}

#[cfg(test)]
mod tests;
