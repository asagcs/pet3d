use crate::config::{PetPosition, Settings};
use crate::state::AppState;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(self) -> i32 {
        self.x.saturating_add(self.w)
    }
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.h)
    }
}

#[derive(Clone, Debug)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub work: Rect,
    pub bounds: Rect,
    pub scale: f64,
    pub primary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorView {
    pub id: String,
    pub name: String,
    pub primary: bool,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceIntent {
    Restore,
    Scale,
    DisplayChange,
}

pub fn clamp_window(x: i32, y: i32, w: i32, h: i32, work: Rect) -> Point {
    let max_x = work.x + (work.w - w).max(0);
    let max_y = work.y + (work.h - h).max(0);
    Point {
        x: x.clamp(work.x, max_x),
        y: y.clamp(work.y, max_y),
    }
}

pub fn ratios(x: i32, y: i32, w: i32, h: i32, work: Rect) -> (f64, f64) {
    let axis = |origin: i32, pos: i32, span: i32, size: i32| {
        let avail = span - size;
        if avail <= 0 {
            0.0
        } else {
            ((pos - origin) as f64 / avail as f64).clamp(0.0, 1.0)
        }
    };
    (axis(work.x, x, work.w, w), axis(work.y, y, work.h, h))
}

pub fn from_ratios(rx: f64, ry: f64, w: i32, h: i32, work: Rect) -> Point {
    let axis = |origin: i32, ratio: f64, span: i32, size: i32| {
        let avail = span - size;
        if avail <= 0 {
            origin
        } else {
            origin + (ratio.clamp(0.0, 1.0) * avail as f64).round() as i32
        }
    };
    clamp_window(
        axis(work.x, rx, work.w, w),
        axis(work.y, ry, work.h, h),
        w,
        h,
        work,
    )
}

pub fn intersect_area(a: Rect, b: Rect) -> i64 {
    let w = (a.right().min(b.right()) - a.x.max(b.x)).max(0) as i64;
    let h = (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0) as i64;
    w * h
}

pub fn window_rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

pub fn default_corner(work: Rect, w: i32, h: i32, scale: f64) -> Point {
    let margin_x = (16.0 * scale).round() as i32;
    let margin_y = (12.0 * scale).round() as i32;
    clamp_window(
        work.right() - w - margin_x,
        work.bottom() - h - margin_y,
        w,
        h,
        work,
    )
}

pub fn dodge_target(x: i32, width: i32, left: i32, span: i32, prefer_right: bool) -> Option<i32> {
    if span < width || width <= 0 {
        return None;
    }
    let max = left + (span - width).max(0);
    let attempt = |right: bool| {
        let step = if right { width } else { -width };
        let target = (x + step).clamp(left, max);
        ((target - x).abs() >= width / 2).then_some(target)
    };
    attempt(prefer_right).or_else(|| attempt(!prefer_right))
}

pub fn assign_ids(screens: &mut [Screen]) {
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for screen in screens.iter() {
        *counts.entry(screen.name.clone()).or_default() += 1;
    }
    for screen in screens.iter_mut() {
        let unique = !screen.name.is_empty() && counts.get(&screen.name) == Some(&1);
        screen.id = if unique {
            screen.name.clone()
        } else {
            format!(
                "{}@{},{}:{}x{}",
                if screen.name.is_empty() {
                    "display"
                } else {
                    screen.name.as_str()
                },
                screen.bounds.x,
                screen.bounds.y,
                screen.bounds.w,
                screen.bounds.h
            )
        };
    }
}

pub fn pick_screen<'a>(
    screens: &'a [Screen],
    monitor_id: Option<&str>,
    last: Option<Rect>,
) -> Option<&'a Screen> {
    if screens.is_empty() {
        return None;
    }
    if let Some(id) = monitor_id.filter(|id| !id.is_empty()) {
        let matches: Vec<_> = screens
            .iter()
            .filter(|screen| screen.id == id || screen.name == id)
            .collect();
        if matches.len() == 1 {
            return Some(matches[0]);
        }
        if matches.len() > 1 {
            if let Some(best) = best_overlap(&matches, last) {
                return Some(best);
            }
        }
    }
    if let Some(best) = best_overlap(&screens.iter().collect::<Vec<_>>(), last) {
        if last.is_some_and(|rect| intersect_area(rect, best.bounds) > 0) {
            return Some(best);
        }
    }
    screens
        .iter()
        .find(|screen| screen.primary)
        .or_else(|| screens.first())
}

fn best_overlap<'a>(screens: &[&'a Screen], last: Option<Rect>) -> Option<&'a Screen> {
    let last = last?;
    screens
        .iter()
        .copied()
        .max_by_key(|screen| intersect_area(last, screen.bounds))
        .filter(|screen| intersect_area(last, screen.bounds) > 0)
}

pub fn migrate_legacy(
    logical_x: i32,
    logical_y: i32,
    screens: &[Screen],
    w: i32,
    h: i32,
) -> Option<(Point, usize)> {
    let mut best: Option<(i64, Point, usize)> = None;
    for (index, screen) in screens.iter().enumerate() {
        let scale = if screen.scale > 0.0 { screen.scale } else { 1.0 };
        let x = (logical_x as f64 * scale).round() as i32;
        let y = (logical_y as f64 * scale).round() as i32;
        let rect = window_rect(x, y, w, h);
        let overlap = intersect_area(rect, screen.bounds);
        if overlap <= 0 {
            continue;
        }
        if best.is_none_or(|(area, _, _)| overlap > area) {
            best = Some((overlap, clamp_window(x, y, w, h, screen.work), index));
        }
    }
    best.map(|(_, point, index)| (point, index))
}

pub fn resolve_restore(
    saved: &PetPosition,
    screens: &[Screen],
    w: i32,
    h: i32,
) -> (Point, Option<PetPosition>) {
    let fallback = screens
        .iter()
        .find(|screen| screen.primary)
        .or_else(|| screens.first());
    let Some(primary) = fallback else {
        return (Point { x: 0, y: 0 }, None);
    };
    let last = match (saved.x, saved.y) {
        (Some(x), Some(y)) if saved.physical => Some(window_rect(x, y, w, h)),
        _ => None,
    };

    if let (Some(rx), Some(ry)) = (saved.rx, saved.ry) {
        let target = pick_screen(screens, saved.monitor.as_deref(), last);
        let screen = target.unwrap_or(primary);
        let missing = saved
            .monitor
            .as_deref()
            .is_some_and(|id| screens.iter().all(|screen| screen.id != id && screen.name != id));
        let point = from_ratios(rx, ry, w, h, screen.work);
        if missing {
            return (point, None);
        }
        let next = anchor_from(point, w, h, screen);
        return (point, Some(next));
    }

    if let (Some(x), Some(y)) = (saved.x, saved.y) {
        if saved.physical {
            let rect = window_rect(x, y, w, h);
            if let Some(screen) = pick_screen(screens, saved.monitor.as_deref(), Some(rect)) {
                let point = clamp_window(x, y, w, h, screen.work);
                return (point, Some(anchor_from(point, w, h, screen)));
            }
        } else if let Some((point, index)) = migrate_legacy(x, y, screens, w, h) {
            return (point, Some(anchor_from(point, w, h, &screens[index])));
        }
        let point = default_corner(primary.work, w, h, primary.scale);
        return (point, None);
    }

    (
        default_corner(primary.work, w, h, primary.scale),
        None,
    )
}

pub fn anchor_from(point: Point, w: i32, h: i32, screen: &Screen) -> PetPosition {
    let (rx, ry) = ratios(point.x, point.y, w, h, screen.work);
    PetPosition {
        x: Some(point.x),
        y: Some(point.y),
        monitor: Some(screen.id.clone()),
        rx: Some(rx),
        ry: Some(ry),
        physical: true,
    }
}

pub fn collect_screens(app: &AppHandle) -> Vec<Screen> {
    let primary = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|monitor| monitor.name().cloned());
    let Ok(monitors) = app.available_monitors() else {
        return Vec::new();
    };
    let mut screens: Vec<Screen> = monitors
        .into_iter()
        .map(|monitor| {
            let bounds = Rect {
                x: monitor.position().x,
                y: monitor.position().y,
                w: monitor.size().width as i32,
                h: monitor.size().height as i32,
            };
            let work = monitor.work_area();
            let name = monitor.name().cloned().unwrap_or_default();
            Screen {
                id: name.clone(),
                name: name.clone(),
                work: Rect {
                    x: work.position.x,
                    y: work.position.y,
                    w: work.size.width as i32,
                    h: work.size.height as i32,
                },
                bounds,
                scale: monitor.scale_factor(),
                primary: primary.as_ref() == Some(&name) && !name.is_empty(),
            }
        })
        .collect();
    if screens.iter().all(|screen| !screen.primary) {
        if let Some(first) = screens.first_mut() {
            first.primary = true;
        }
    }
    assign_ids(&mut screens);
    screens
}

pub fn fingerprint(screens: &[Screen]) -> String {
    screens
        .iter()
        .map(|screen| {
            format!(
                "{}:{}x{}+{}+{}:{:.3}:{}x{}+{}+{}",
                screen.id,
                screen.bounds.w,
                screen.bounds.h,
                screen.bounds.x,
                screen.bounds.y,
                screen.scale,
                screen.work.w,
                screen.work.h,
                screen.work.x,
                screen.work.y
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn pet_size(app: &AppHandle, settings: &Settings, screens: &[Screen]) -> (i32, i32) {
    if let Some(pet) = app.get_webview_window("pet") {
        if let Ok(size) = pet.outer_size() {
            if size.width > 0 && size.height > 0 {
                return (size.width as i32, size.height as i32);
            }
        }
    }
    let scale = screens
        .iter()
        .find(|screen| screen.primary)
        .map(|screen| screen.scale)
        .unwrap_or(1.0);
    let (base_w, base_h) = crate::windows::PET_SIZE;
    (
        (base_w * settings.pet.scale * scale).round() as i32,
        (base_h * settings.pet.scale * scale).round() as i32,
    )
}

fn apply_size(app: &AppHandle, settings: &Settings) {
    if let Some(pet) = app.get_webview_window("pet") {
        let (base_w, base_h) = crate::windows::PET_SIZE;
        let _ = pet.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            base_w * settings.pet.scale,
            base_h * settings.pet.scale,
        )));
    }
}

fn move_pet(app: &AppHandle, point: Point) {
    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_position(tauri::Position::Physical(PhysicalPosition::new(
            point.x, point.y,
        )));
    }
}

pub fn apply(app: &AppHandle, intent: PlaceIntent) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let settings = state.config.get();
    apply_size(app, &settings);
    let screens = collect_screens(app);
    if screens.is_empty() {
        return;
    }
    let (w, h) = pet_size(app, &settings, &screens);
    let (point, migrated) = resolve_restore(&settings.pet.position, &screens, w, h);
    move_pet(app, point);
    if intent != PlaceIntent::DisplayChange {
        if let Some(anchor) = migrated {
            if settings.pet.position.rx.is_none() || !settings.pet.position.physical {
                state.config.set_anchor(anchor);
            }
        }
    }
}

pub fn save_user_position(app: &AppHandle, x: i32, y: i32) -> Result<PetPosition, String> {
    let state = app.state::<AppState>();
    let settings = state.config.get();
    let screens = collect_screens(app);
    let (w, h) = pet_size(app, &settings, &screens);
    let rect = window_rect(x, y, w, h);
    let screen = pick_screen(&screens, None, Some(rect))
        .ok_or_else(|| "找不到可用显示器".to_string())?;
    let point = clamp_window(x, y, w, h, screen.work);
    move_pet(app, point);
    let anchor = anchor_from(point, w, h, screen);
    state.config.set_anchor(anchor.clone());
    Ok(anchor)
}

pub fn place_on_monitor(app: &AppHandle, monitor_id: Option<&str>, reset: bool) -> Result<PetPosition, String> {
    let state = app.state::<AppState>();
    let settings = state.config.get();
    apply_size(app, &settings);
    let screens = collect_screens(app);
    let (w, h) = pet_size(app, &settings, &screens);
    let screen = if let Some(id) = monitor_id {
        screens
            .iter()
            .find(|screen| screen.id == id)
            .ok_or_else(|| "目标显示器不可用".to_string())?
    } else {
        screens
            .iter()
            .find(|screen| screen.primary)
            .or_else(|| screens.first())
            .ok_or_else(|| "找不到主显示器".to_string())?
    };
    let point = if reset || settings.pet.position.rx.is_none() {
        default_corner(screen.work, w, h, screen.scale)
    } else {
        from_ratios(
            settings.pet.position.rx.unwrap_or(1.0),
            settings.pet.position.ry.unwrap_or(1.0),
            w,
            h,
            screen.work,
        )
    };
    move_pet(app, point);
    let anchor = anchor_from(point, w, h, screen);
    state.config.set_anchor(anchor.clone());
    state.config.flush_now();
    Ok(anchor)
}

pub fn recover_to_primary(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let _ = state.config.patch(serde_json::json!({ "pet": { "opacity": 1.0 } }))?;
    state.config.flush_now();
    let settings = state.config.get();
    let _ = app.emit("settings://changed", &settings);
    crate::windows::show_pet(app);
    place_on_monitor(app, None, false)?;
    Ok(())
}

pub fn list_monitors(app: &AppHandle) -> Vec<MonitorView> {
    collect_screens(app)
        .into_iter()
        .map(|screen| MonitorView {
            name: if screen.name.is_empty() {
                screen.id.clone()
            } else {
                screen.name
            },
            id: screen.id,
            primary: screen.primary,
            scale: screen.scale,
        })
        .collect()
}

pub fn start_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = String::new();
        let mut pending: Option<Instant> = None;
        let mut last_tick = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(400));
            let now = Instant::now();
            let woke = now.duration_since(last_tick) >= Duration::from_secs(5);
            last_tick = now;
            let screens = collect_screens(&app);
            let next = fingerprint(&screens);
            if last.is_empty() {
                last = next;
                continue;
            }
            if next != last || woke {
                pending = Some(now);
                last = next;
            }
            if pending.is_some_and(|at| now.duration_since(at) >= Duration::from_millis(600)) {
                let masked = app
                    .try_state::<AppState>()
                    .is_some_and(|state| state.mask_session.lock().is_some());
                if masked {
                    continue;
                }
                pending = None;
                apply(&app, PlaceIntent::DisplayChange);
            }
        }
    });
}

pub fn after_scale(app: &AppHandle) {
    apply(app, PlaceIntent::Scale);
}

#[allow(dead_code)]
pub fn physical_size_hint(logical_w: f64, logical_h: f64, scale: f64) -> PhysicalSize<u32> {
    PhysicalSize::new(
        (logical_w * scale).round().max(1.0) as u32,
        (logical_h * scale).round().max(1.0) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: &str, x: i32, y: i32, w: i32, h: i32, scale: f64, primary: bool) -> Screen {
        Screen {
            id: id.into(),
            name: id.into(),
            work: Rect { x, y, w, h },
            bounds: Rect { x, y, w, h },
            scale,
            primary,
        }
    }

    #[test]
    fn negative_secondary_coords_stay_on_left_and_top_screens() {
        let left = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let top = Rect {
            x: 0,
            y: -1080,
            w: 1920,
            h: 1080,
        };
        assert_eq!(clamp_window(-1800, 40, 200, 240, left), Point { x: -1800, y: 40 });
        assert_eq!(clamp_window(20, -900, 200, 240, top), Point { x: 20, y: -900 });
        assert_eq!(clamp_window(-2000, -20, 200, 240, left).x, -1920);
    }

    #[test]
    fn ratios_stick_when_window_fills_work_area() {
        let work = Rect {
            x: 0,
            y: 0,
            w: 180,
            h: 200,
        };
        assert_eq!(ratios(10, 10, 200, 240, work), (0.0, 0.0));
        assert_eq!(from_ratios(0.8, 0.4, 200, 240, work), Point { x: 0, y: 0 });
    }

    #[test]
    fn duplicate_names_pick_by_overlap_then_primary() {
        let mut screens = vec![
            screen("DISPLAY", 0, 0, 1920, 1080, 1.5, true),
            screen("DISPLAY", -1920, 0, 1920, 1080, 1.0, false),
        ];
        screens[0].name = "DISPLAY".into();
        screens[1].name = "DISPLAY".into();
        assign_ids(&mut screens);
        assert_ne!(screens[0].id, screens[1].id);
        let last = window_rect(-1700, 40, 200, 240);
        let picked = pick_screen(&screens, Some("DISPLAY"), Some(last)).unwrap();
        assert_eq!(picked.bounds.x, -1920);
        let missing = pick_screen(&screens, Some("GONE"), None).unwrap();
        assert!(missing.primary);
    }

    #[test]
    fn legacy_logical_coords_migrate_on_candidate_scale() {
        let screens = vec![
            screen("primary", 0, 0, 2560, 1440, 1.5, true),
            screen("left", -1920, 0, 1920, 1080, 1.0, false),
        ];
        let (point, index) = migrate_legacy(-1600, 80, &screens, 210, 260).unwrap();
        assert_eq!(index, 1);
        assert_eq!(point, Point { x: -1600, y: 80 });
        let saved = PetPosition {
            x: Some(-1600),
            y: Some(80),
            physical: false,
            ..PetPosition::default()
        };
        let (restored, anchor) = resolve_restore(&saved, &screens, 210, 260);
        assert_eq!(restored.x, -1600);
        assert_eq!(anchor.unwrap().monitor.as_deref(), Some("left"));
    }

    #[test]
    fn missing_monitor_falls_back_without_rewriting_anchor() {
        let screens = vec![screen("primary", 0, 0, 1920, 1040, 1.0, true)];
        let saved = PetPosition {
            x: Some(-1600),
            y: Some(80),
            monitor: Some("left".into()),
            rx: Some(0.1),
            ry: Some(0.1),
            physical: true,
        };
        let (point, persist) = resolve_restore(&saved, &screens, 210, 260);
        assert!(persist.is_none());
        assert!(point.x >= 0);
    }

    #[test]
    fn dodge_stays_put_when_neither_side_fits() {
        assert_eq!(dodge_target(0, 200, 0, 1920, true), Some(200));
        assert_eq!(dodge_target(-200, 200, -1920, 1920, true), Some(-400));
        assert_eq!(dodge_target(0, 400, 0, 500, true), None);
        assert_eq!(dodge_target(10, 300, 0, 280, false), None);
    }

    #[test]
    fn user_anchor_clamps_overflow_and_keeps_ratio() {
        let work = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1040,
        };
        let point = clamp_window(-100, 2000, 210, 260, work);
        assert_eq!(point, Point { x: -210, y: 780 });
        let (rx, ry) = ratios(point.x, point.y, 210, 260, work);
        assert!((rx - 1.0).abs() < 1e-9);
        assert!((ry - 1.0).abs() < 1e-9);
    }
}
