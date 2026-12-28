use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LunchHours {
    #[serde(default = "default_lunch_on")]
    pub enabled: bool,
    #[serde(default = "default_lunch_start")]
    pub start: String,
    #[serde(default = "default_lunch_end")]
    pub end: String,
}

impl Default for LunchHours {
    fn default() -> Self {
        Self {
            enabled: true,
            start: default_lunch_start(),
            end: default_lunch_end(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkHours {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_days")]
    pub days: Vec<u8>,
    #[serde(default = "default_start")]
    pub start: String,
    #[serde(default = "default_end")]
    pub end: String,
    #[serde(default)]
    pub lunch: LunchHours,
}

impl Default for WorkHours {
    fn default() -> Self {
        Self {
            enabled: false,
            days: default_days(),
            start: default_start(),
            end: default_end(),
            lunch: LunchHours::default(),
        }
    }
}

fn default_lunch_on() -> bool {
    true
}
fn default_lunch_start() -> String {
    "12:00".into()
}
fn default_lunch_end() -> String {
    "13:00".into()
}
fn default_days() -> Vec<u8> {
    vec![1, 2, 3, 4, 5]
}
fn default_start() -> String {
    "09:00".into()
}
fn default_end() -> String {
    "18:00".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkPause {
    OffHours,
    Lunch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkEval {
    pub allow: bool,
    pub pause: Option<WorkPause>,
    pub next_boundary: Option<i64>,
    pub next_work_start: Option<i64>,
    pub next_lunch_start: Option<i64>,
    pub next_lunch_end: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkPreview {
    pub ok: bool,
    pub error: Option<String>,
    pub next_work_start: Option<i64>,
    pub next_lunch_start: Option<i64>,
    pub next_lunch_end: Option<i64>,
}

pub fn parse_hm(value: &str) -> Result<u16, String> {
    let bytes = value.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return Err("时间格式应为 HH:mm".into());
    }
    let hour: u16 = value[..2].parse().map_err(|_| "小时无效".to_string())?;
    let minute: u16 = value[3..].parse().map_err(|_| "分钟无效".to_string())?;
    if hour > 23 || minute > 59 {
        return Err("时间超出范围".into());
    }
    Ok(hour * 60 + minute)
}

impl WorkHours {
    pub fn validate(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        if self.days.is_empty() {
            return Err("请至少选择一个工作日".into());
        }
        let mut seen = [false; 8];
        for day in &self.days {
            if !(1..=7).contains(day) {
                return Err("工作日必须是周一至周日".into());
            }
            if seen[*day as usize] {
                return Err("工作日不能重复".into());
            }
            seen[*day as usize] = true;
        }
        let start = parse_hm(&self.start)?;
        let end = parse_hm(&self.end)?;
        if start == end {
            return Err("上班和下班时间不能相同".into());
        }
        if self.lunch.enabled {
            let lunch_start = parse_hm(&self.lunch.start)?;
            let lunch_end = parse_hm(&self.lunch.end)?;
            if lunch_start == lunch_end {
                return Err("午休起止时间不能相同".into());
            }
            if !lunch_inside(start, end, lunch_start, lunch_end) {
                return Err("午休必须落在当前班次内".into());
            }
        }
        Ok(())
    }

    pub fn evaluate(&self, now: DateTime<Local>) -> WorkEval {
        if !self.enabled || self.validate().is_err() {
            return WorkEval {
                allow: true,
                pause: None,
                next_boundary: None,
                next_work_start: None,
                next_lunch_start: None,
                next_lunch_end: None,
            };
        }
        let start = parse_hm(&self.start).unwrap_or(0);
        let end = parse_hm(&self.end).unwrap_or(0);
        let minute = (now.hour() * 60 + now.minute()) as u16;
        let today = now.date_naive();
        if let Some(shift_day) = active_shift_day(self, today, minute, start, end) {
            if self.lunch.enabled {
                let lunch_start = parse_hm(&self.lunch.start).unwrap();
                let lunch_end = parse_hm(&self.lunch.end).unwrap();
                if in_lunch(minute, start, end, lunch_start, lunch_end) {
                    let until = stamp_on_shift(shift_day, start, lunch_end);
                    return WorkEval {
                        allow: false,
                        pause: Some(WorkPause::Lunch),
                        next_boundary: until,
                        next_work_start: next_work_start(self, now),
                        next_lunch_start: stamp_on_shift(shift_day, start, lunch_start),
                        next_lunch_end: until,
                    };
                }
            }
            let next = if self.lunch.enabled {
                let lunch_start = parse_hm(&self.lunch.start).unwrap();
                if before_lunch(minute, start, end, lunch_start) {
                    stamp_on_shift(shift_day, start, lunch_start)
                } else {
                    stamp_on_shift(shift_day, start, end)
                }
            } else {
                stamp_on_shift(shift_day, start, end)
            };
            return WorkEval {
                allow: true,
                pause: None,
                next_boundary: next,
                next_work_start: next_work_start(self, now),
                next_lunch_start: next_lunch(self, now).0,
                next_lunch_end: next_lunch(self, now).1,
            };
        }
        WorkEval {
            allow: false,
            pause: Some(WorkPause::OffHours),
            next_boundary: next_work_start(self, now),
            next_work_start: next_work_start(self, now),
            next_lunch_start: next_lunch(self, now).0,
            next_lunch_end: next_lunch(self, now).1,
        }
    }

    pub fn preview(&self, now: DateTime<Local>) -> WorkPreview {
        match self.validate() {
            Ok(()) => {
                let eval = self.evaluate(now);
                WorkPreview {
                    ok: true,
                    error: None,
                    next_work_start: eval.next_work_start,
                    next_lunch_start: eval.next_lunch_start,
                    next_lunch_end: eval.next_lunch_end,
                }
            }
            Err(error) => WorkPreview {
                ok: false,
                error: Some(error),
                next_work_start: None,
                next_lunch_start: None,
                next_lunch_end: None,
            },
        }
    }
}

fn overnight(start: u16, end: u16) -> bool {
    start > end
}

fn lunch_inside(start: u16, end: u16, lunch_start: u16, lunch_end: u16) -> bool {
    offset(start, end, lunch_start).is_some()
        && offset(start, end, lunch_end.saturating_sub(1)).is_some()
        && span(lunch_start, lunch_end) <= span(start, end)
}

fn span(start: u16, end: u16) -> u16 {
    if start < end {
        end - start
    } else {
        1440 - start + end
    }
}

fn offset(start: u16, end: u16, minute: u16) -> Option<u16> {
    if !overnight(start, end) {
        (minute >= start && minute < end).then(|| minute - start)
    } else if minute >= start {
        Some(minute - start)
    } else if minute < end {
        Some(1440 - start + minute)
    } else {
        None
    }
}

fn in_lunch(minute: u16, start: u16, end: u16, lunch_start: u16, lunch_end: u16) -> bool {
    match (
        offset(start, end, minute),
        offset(start, end, lunch_start),
        offset(start, end, lunch_end),
    ) {
        (Some(now), Some(from), Some(to)) if from < to => now >= from && now < to,
        (Some(now), Some(from), Some(to)) => now >= from || now < to,
        _ => false,
    }
}

fn before_lunch(minute: u16, start: u16, end: u16, lunch_start: u16) -> bool {
    match (offset(start, end, minute), offset(start, end, lunch_start)) {
        (Some(now), Some(lunch)) => now < lunch,
        _ => false,
    }
}

fn weekday(date: NaiveDate) -> u8 {
    date.weekday().number_from_monday() as u8
}

fn active_shift_day(
    rules: &WorkHours,
    today: NaiveDate,
    minute: u16,
    start: u16,
    end: u16,
) -> Option<NaiveDate> {
    if rules.days.contains(&weekday(today)) && offset(start, end, minute).is_some() && minute >= start
    {
        return Some(today);
    }
    if overnight(start, end) && minute < end {
        let yesterday = today.pred_opt()?;
        if rules.days.contains(&weekday(yesterday)) {
            return Some(yesterday);
        }
    }
    if !overnight(start, end)
        && rules.days.contains(&weekday(today))
        && offset(start, end, minute).is_some()
    {
        return Some(today);
    }
    None
}

fn local_stamp(date: NaiveDate, minute: u16) -> Option<i64> {
    let time = NaiveTime::from_hms_opt((minute / 60) as u32, (minute % 60) as u32, 0)?;
    Local
        .from_local_datetime(&date.and_time(time))
        .earliest()
        .map(|dt| dt.timestamp())
}

fn stamp_on_shift(shift_day: NaiveDate, start: u16, minute: u16) -> Option<i64> {
    let date = if overnight(start, parse_end_for_stamp(start, minute)) && minute < start {
        shift_day.succ_opt()?
    } else if minute < start {
        shift_day.succ_opt()?
    } else {
        shift_day
    };
    local_stamp(date, minute)
}

fn parse_end_for_stamp(start: u16, minute: u16) -> u16 {
    if minute < start {
        start.saturating_sub(1).max(1)
    } else {
        start
    }
}

fn next_work_start(rules: &WorkHours, now: DateTime<Local>) -> Option<i64> {
    let start = parse_hm(&rules.start).ok()?;
    for add in 0..8 {
        let date = now.date_naive() + Duration::days(add);
        if !rules.days.contains(&weekday(date)) {
            continue;
        }
        let stamp = local_stamp(date, start)?;
        if stamp > now.timestamp() {
            return Some(stamp);
        }
    }
    None
}

fn next_lunch(rules: &WorkHours, now: DateTime<Local>) -> (Option<i64>, Option<i64>) {
    if !rules.enabled || !rules.lunch.enabled {
        return (None, None);
    }
    let start = match parse_hm(&rules.start) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    let lunch_start = match parse_hm(&rules.lunch.start) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    let lunch_end = match parse_hm(&rules.lunch.end) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    for add in 0..8 {
        let date = now.date_naive() + Duration::days(add - 1);
        if !rules.days.contains(&weekday(date)) {
            continue;
        }
        let from = stamp_on_shift(date, start, lunch_start);
        let to = stamp_on_shift(date, start, lunch_end);
        if to.is_some_and(|end| end > now.timestamp()) {
            return (from, to);
        }
    }
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    fn weekday_rules() -> WorkHours {
        WorkHours {
            enabled: true,
            ..WorkHours::default()
        }
    }

    #[test]
    fn disabled_rules_keep_old_all_day_behavior() {
        let eval = WorkHours::default().evaluate(at(2026, 12, 28, 21, 0));
        assert!(eval.allow && eval.pause.is_none());
    }

    #[test]
    fn weekday_shift_is_left_closed_right_open() {
        let rules = weekday_rules();
        assert!(rules.evaluate(at(2026, 12, 28, 9, 0)).allow);
        assert!(!rules.evaluate(at(2026, 12, 28, 18, 0)).allow);
        let lunch = rules.evaluate(at(2026, 12, 28, 12, 0));
        assert_eq!(lunch.pause, Some(WorkPause::Lunch));
        assert!(rules.evaluate(at(2026, 12, 28, 13, 0)).allow);
    }

    #[test]
    fn friday_night_shift_keeps_saturday_lunch_and_stops_daytime() {
        let rules = WorkHours {
            enabled: true,
            days: vec![5],
            start: "22:00".into(),
            end: "06:00".into(),
            lunch: LunchHours {
                enabled: true,
                start: "02:00".into(),
                end: "02:30".into(),
            },
        };
        assert!(rules.validate().is_ok());
        assert!(rules.evaluate(at(2026, 12, 25, 22, 0)).allow);
        assert_eq!(
            rules.evaluate(at(2026, 12, 26, 2, 0)).pause,
            Some(WorkPause::Lunch)
        );
        assert!(rules.evaluate(at(2026, 12, 26, 2, 30)).allow);
        assert_eq!(
            rules.evaluate(at(2026, 12, 26, 10, 0)).pause,
            Some(WorkPause::OffHours)
        );
    }

    #[test]
    fn enabled_rules_reject_empty_days_same_bounds_and_outside_lunch() {
        let mut rules = weekday_rules();
        rules.days.clear();
        assert!(rules.validate().is_err());
        rules = weekday_rules();
        rules.end = rules.start.clone();
        assert!(rules.validate().is_err());
        rules = weekday_rules();
        rules.lunch.start = "08:00".into();
        rules.lunch.end = "08:30".into();
        assert!(rules.validate().is_err());
        rules = weekday_rules();
        rules.start = "09:60".into();
        assert!(rules.validate().is_err());
    }
}
