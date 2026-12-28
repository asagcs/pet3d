use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, Offset, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const RULE_VERSION: i64 = 1;
const OFFSET_KEY: &str = "achievement_day_offset_minutes";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Condition {
    Confirmed,
    ActiveDays,
}

pub struct Definition {
    pub id: &'static str,
    pub condition: Condition,
    pub target: u32,
    pub reward: &'static str,
    pub default_enabled: bool,
}

pub const DEFINITIONS: [Definition; 4] = [
    Definition { id: "first_break", condition: Condition::Confirmed, target: 1, reward: "badge", default_enabled: true },
    Definition { id: "five_breaks", condition: Condition::Confirmed, target: 5, reward: "greeting", default_enabled: true },
    Definition { id: "three_days", condition: Condition::ActiveDays, target: 3, reward: "title", default_enabled: true },
    Definition { id: "thirty_breaks", condition: Condition::Confirmed, target: 30, reward: "bubble_color", default_enabled: false },
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Facts {
    pub confirmed: u32,
    pub active_days: u32,
}

impl Definition {
    pub fn value(&self, facts: Facts) -> u32 {
        match self.condition {
            Condition::Confirmed => facts.confirmed,
            Condition::ActiveDays => facts.active_days,
        }
    }

    pub fn met(&self, facts: Facts) -> bool {
        self.value(facts) >= self.target
    }
}

pub fn definition(id: &str) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.id == id)
}

pub fn newly_unlocked(facts: Facts, owned: &BTreeSet<String>) -> Vec<&'static Definition> {
    DEFINITIONS
        .iter()
        .filter(|d| d.met(facts) && !owned.contains(d.id))
        .collect()
}

fn parse_time(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(at) = DateTime::parse_from_rfc3339(raw) {
        return Some(at.with_timezone(&Utc));
    }
    for format in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(at) = NaiveDateTime::parse_from_str(raw, format) {
            return Some(at.and_utc());
        }
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|at| at.and_utc())
}

pub fn facts_from<'a>(times: impl IntoIterator<Item = &'a str>, offset_minutes: i32) -> Facts {
    let zone = FixedOffset::east_opt(offset_minutes * 60).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let mut confirmed = 0;
    let mut days = BTreeSet::new();
    for raw in times {
        confirmed += 1;
        if let Some(at) = parse_time(raw) {
            days.insert(at.with_timezone(&zone).date_naive());
        }
    }
    Facts { confirmed, active_days: days.len() as u32 }
}

pub fn local_offset_minutes() -> i32 {
    Local::now().offset().fix().local_minus_utc() / 60
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Unlock {
    pub id: String,
    pub unlocked_at: String,
    pub source: String,
    pub rule_version: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub day_offset_minutes: i32,
    pub unlocks: Vec<Unlock>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: &'static str,
    pub reward: &'static str,
    pub current: u32,
    pub target: u32,
    pub unlocked_at: Option<String>,
    pub enabled: bool,
}

pub fn create_tables(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS achievement_unlocks (
          achievement_id TEXT PRIMARY KEY,
          unlocked_at    TEXT NOT NULL,
          source         TEXT NOT NULL,
          rule_version   INTEGER NOT NULL,
          enabled        INTEGER NOT NULL DEFAULT 1
        );",
    )?;
    db.execute(
        "INSERT OR IGNORE INTO meta(key, value) VALUES(?1, ?2)",
        params![OFFSET_KEY, local_offset_minutes().to_string()],
    )?;
    evaluate(db, "migration", Utc::now())?;
    Ok(())
}

fn offset(db: &Connection) -> rusqlite::Result<i32> {
    let raw: Option<String> = db
        .query_row("SELECT value FROM meta WHERE key=?1", [OFFSET_KEY], |r| r.get(0))
        .optional()?;
    Ok(raw.and_then(|v| v.parse().ok()).unwrap_or_else(local_offset_minutes))
}

pub fn facts(db: &Connection) -> rusqlite::Result<Facts> {
    let mut stmt = db.prepare("SELECT fired_at FROM reminder_log WHERE action='acked'")?;
    let times = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(facts_from(times.iter().map(String::as_str), offset(db)?))
}

fn unlocks(db: &Connection) -> rusqlite::Result<Vec<Unlock>> {
    let mut stmt = db.prepare(
        "SELECT achievement_id, unlocked_at, source, rule_version, enabled
         FROM achievement_unlocks ORDER BY achievement_id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Unlock {
            id: r.get(0)?,
            unlocked_at: r.get(1)?,
            source: r.get(2)?,
            rule_version: r.get(3)?,
            enabled: r.get(4)?,
        })
    })?;
    rows.collect()
}

fn insert(db: &Connection, unlock: &Unlock) -> rusqlite::Result<usize> {
    db.execute(
        "INSERT OR IGNORE INTO achievement_unlocks(achievement_id, unlocked_at, source, rule_version, enabled)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![unlock.id, unlock.unlocked_at, unlock.source, unlock.rule_version, unlock.enabled],
    )
}

/// Callers run this inside the transaction that recorded the new fact.
pub fn evaluate(db: &Connection, source: &str, now: DateTime<Utc>) -> rusqlite::Result<Vec<String>> {
    let owned = unlocks(db)?.into_iter().map(|u| u.id).collect();
    let mut added = Vec::new();
    for def in newly_unlocked(facts(db)?, &owned) {
        let unlock = Unlock {
            id: def.id.into(),
            unlocked_at: now.to_rfc3339(),
            source: source.into(),
            rule_version: RULE_VERSION,
            enabled: def.default_enabled,
        };
        if insert(db, &unlock)? == 1 {
            added.push(unlock.id);
        }
    }
    Ok(added)
}

pub fn views(db: &Connection) -> rusqlite::Result<Vec<View>> {
    let facts = facts(db)?;
    let owned = unlocks(db)?;
    Ok(DEFINITIONS
        .iter()
        .map(|def| {
            let unlock = owned.iter().find(|u| u.id == def.id);
            View {
                id: def.id,
                reward: def.reward,
                current: def.value(facts).min(def.target),
                target: def.target,
                unlocked_at: unlock.map(|u| u.unlocked_at.clone()),
                enabled: unlock.is_some_and(|u| u.enabled),
            }
        })
        .collect())
}

pub fn set_enabled(db: &Connection, id: &str, enabled: bool) -> Result<(), String> {
    if definition(id).is_none() {
        return Err("未知成就".into());
    }
    let changed = db
        .execute(
            "UPDATE achievement_unlocks SET enabled=?2 WHERE achievement_id=?1",
            params![id, enabled],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("该成就尚未解锁".into());
    }
    Ok(())
}

pub fn snapshot(db: &Connection) -> rusqlite::Result<Snapshot> {
    Ok(Snapshot { day_offset_minutes: offset(db)?, unlocks: unlocks(db)? })
}

pub fn validate<'a>(snapshot: &Snapshot, confirmed: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    if !(-14 * 60..=14 * 60).contains(&snapshot.day_offset_minutes) {
        return Err("备份中的成就时区无效".into());
    }
    let facts = facts_from(confirmed, snapshot.day_offset_minutes);
    let mut seen = BTreeSet::new();
    for unlock in &snapshot.unlocks {
        let def = definition(&unlock.id).ok_or("备份中含有未知成就")?;
        if !seen.insert(def.id)
            || DateTime::parse_from_rfc3339(&unlock.unlocked_at).is_err()
            || !matches!(unlock.source.as_str(), "migration" | "confirm" | "restore")
            || unlock.rule_version < 1
            || unlock.rule_version > RULE_VERSION
            || !def.met(facts)
        {
            return Err("备份中的成就记录无效".into());
        }
    }
    Ok(())
}

/// Replaces every unlock. A missing snapshot is recomputed from the restored facts.
pub fn restore(db: &Connection, snapshot: Option<&Snapshot>) -> rusqlite::Result<()> {
    db.execute("DELETE FROM achievement_unlocks", [])?;
    match snapshot {
        Some(snapshot) => {
            db.execute(
                "INSERT INTO meta(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![OFFSET_KEY, snapshot.day_offset_minutes.to_string()],
            )?;
            for unlock in &snapshot.unlocks {
                insert(db, unlock)?;
            }
        }
        None => {
            let latest: Option<String> = db.query_row(
                "SELECT max(fired_at) FROM reminder_log WHERE action='acked'",
                [],
                |r| r.get(0),
            )?;
            let at = latest.as_deref().and_then(parse_time).unwrap_or(DateTime::<Utc>::UNIX_EPOCH);
            evaluate(db, "restore", at)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
