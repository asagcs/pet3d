use crate::{db::task_repo, state::AppState};
use chrono::{DateTime, Local, Utc};
use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[cfg(test)]
mod tests;

#[derive(Serialize, Default)]
pub struct Day {
    date: String,
    shown: u32,
    confirmed: u32,
    skipped: u32,
    snoozed: u32,
    completed: u32,
    tasks: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    days: Vec<Day>,
    points: u32,
    pending_id: Option<i64>,
    achievements: Vec<crate::achievements::View>,
}

// Only the newest reminder can be confirmed. A timeout leaves it eligible,
// while a skip, snooze or previous confirmation closes the opportunity.
fn pending(db: &Connection, now: DateTime<Utc>) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "SELECT (
        SELECT id FROM (
            SELECT id,action,fired_at FROM reminder_log
            WHERE action IN ('shown','acked','skipped','snoozed')
            ORDER BY id DESC LIMIT 1
        ) WHERE action='shown'
          AND julianday(fired_at) BETWEEN julianday(?1)-30.0/1440 AND julianday(?1)
    )",
        [now.to_rfc3339()],
        |row| row.get(0),
    )
}

fn report(db: &Connection, now: DateTime<Utc>) -> rusqlite::Result<Report> {
    let today = now.with_timezone(&Local).date_naive();
    let start = today - chrono::Duration::days(34);
    let mut days: Vec<_> = (0..35)
        .map(|i| Day {
            date: (start + chrono::Duration::days(i)).to_string(),
            ..Day::default()
        })
        .collect();
    let points = db.query_row(
        "SELECT count(*) FROM reminder_log WHERE action='acked'",
        [],
        |row| row.get(0),
    )?;
    let mut stmt = db.prepare(
        "
        WITH events(day,action) AS (
          SELECT date(fired_at,'localtime'),action FROM reminder_log
          UNION ALL
          SELECT date(completed_at,'localtime'),'task' FROM tasks
            WHERE status=1 AND deleted_at IS NULL
        )
        SELECT day,action,count(*) FROM events WHERE day BETWEEN ?1 AND ?2 GROUP BY day,action",
    )?;
    let mut rows = stmt.query([start.to_string(), today.to_string()])?;
    while let Some(row) = rows.next()? {
        let date: String = row.get(0)?;
        let Some(day) = days.iter_mut().find(|d| d.date == date) else {
            continue;
        };
        let count = row.get(2)?;
        match row.get::<_, String>(1)?.as_str() {
            "shown" => day.shown = count,
            "acked" => day.confirmed = count,
            "skipped" => day.skipped = count,
            "snoozed" => day.snoozed = count,
            "completed" => day.completed = count,
            "task" => day.tasks = count,
            _ => {}
        }
    }
    Ok(Report {
        days,
        points,
        pending_id: pending(db, now)?,
        achievements: crate::achievements::views(db)?,
    })
}

#[tauri::command]
pub fn progress_report(state: State<AppState>) -> Result<Report, String> {
    report(&state.db.lock(), Utc::now()).map_err(|e| e.to_string())
}

#[cfg(test)]
fn confirm(db: &Connection, id: i64) -> Result<u32, String> {
    confirm_and_unlock(db, id).map(|(points, _)| points)
}

pub(crate) fn confirm_and_unlock(db: &Connection, id: i64) -> Result<(u32, Vec<String>), String> {
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    if pending(&tx, Utc::now()).map_err(|e| e.to_string())? != Some(id) {
        return Err("本次提醒已处理或超过 30 分钟".into());
    }
    task_repo::log_reminder(&tx, "acked", None)?;
    let points = tx
        .query_row(
            "SELECT count(*) FROM reminder_log WHERE action='acked'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let unlocked = crate::achievements::evaluate(&tx, "confirm", Utc::now()).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok((points, unlocked))
}

#[tauri::command]
pub fn achievement_set_enabled(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    crate::achievements::set_enabled(&state.db.lock(), &id, enabled)?;
    let _ = app.emit("achievement://changed", ());
    Ok(())
}

#[tauri::command]
pub fn reminder_ack(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    if state.mask_session.lock().is_some() {
        return Err("请在遮罩结束后确认".into());
    }
    let (points, unlocked) = confirm_and_unlock(&state.db.lock(), id)?;
    state.reminder.reset();
    state.reminder.cancel_follow_up();
    let _ = crate::reminder::publish(&app, &state.reminder_status());
    let _ = app.emit("progress://confirmed", points);
    if !unlocked.is_empty() {
        let _ = app.emit("achievement://unlocked", unlocked);
    }
    Ok(())
}
