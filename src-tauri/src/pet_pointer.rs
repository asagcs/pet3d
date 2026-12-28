mod home;
use crate::state::AppState;
use home::ReturnHome;
use std::time::{Duration, Instant};
use tauri::Manager;

pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut home = ReturnHome::default();
        let mut dodge = Dodge::default();
        let mut last_ignore: Option<bool> = None;
        loop {
            std::thread::sleep(Duration::from_millis(33)); // ~30Hz
            let Some(state) = app.try_state::<AppState>() else {
                continue;
            };
            let settings = state.config.get();
            let forced = *state.force_cursor.read();
            let masked = state.mask_session.lock().is_some();
            let visible_now = app
                .get_webview_window("pet")
                .is_some_and(|pet| pet.is_visible().unwrap_or(false));
            let can_dodge = dodge_allowed(
                settings.pet.dodge,
                settings.pet.click_through,
                settings.pet.position_locked,
                forced.is_some(),
                masked,
                visible_now,
            );
            if !can_dodge {
                dodge.entered = None;
                if home.active()
                    && (settings.pet.position_locked
                        || !settings.pet.dodge
                        || !settings.pet.click_through)
                {
                    home.clear();
                    crate::pet_place::apply(&app, crate::pet_place::PlaceIntent::Restore);
                } else {
                    home.pause();
                }
            }
            if !settings.pet.click_through {
                if last_ignore != Some(false) {
                    if let Some(pet) = app.get_webview_window("pet") {
                        let _ = pet.set_ignore_cursor_events(false);
                    }
                    last_ignore = Some(false);
                }
                continue;
            }

            // 强制覆盖（拖拽/气泡/菜单）
            if let Some(force) = forced {
                if last_ignore != Some(force) {
                    if let Some(pet) = app.get_webview_window("pet") {
                        let _ = pet.set_ignore_cursor_events(force);
                    }
                    last_ignore = Some(force);
                }
                continue;
            }

            let Some(pet) = app.get_webview_window("pet") else {
                continue;
            };
            if !pet.is_visible().unwrap_or(false) || masked {
                dodge.entered = None;
                std::thread::sleep(Duration::from_millis(220));
                continue;
            }

            let Ok(outer_pos) = pet.outer_position() else {
                continue;
            };
            let Ok(scale) = pet.scale_factor() else {
                continue;
            };
            let hit = *state.hit_area.read();
            if hit.r <= 0.0 {
                continue;
            }

            let (mx, my) = cursor_pos();
            if home.active() {
                if let Ok(size) = pet.outer_size() {
                    if let Some(origin) = home.poll(outer_pos, size, (mx, my), Instant::now()) {
                        if let Ok(Some(mon)) = pet.current_monitor() {
                            let work = mon.work_area();
                            if home::fits(origin, size, work.position, work.size) {
                                let _ = pet.set_position(origin);
                                continue;
                            }
                        }
                    }
                }
            }
            let local_x = (mx - outer_pos.x as f64) / scale;
            let local_y = (my - outer_pos.y as f64) / scale;
            let dx = local_x - hit.cx;
            let dy = local_y - hit.cy;
            let inside = dx * dx + dy * dy <= hit.r * hit.r;
            // Only transparent side margins trigger a move. Keep the body available for interaction.
            let near =
                settings.pet.dodge && dx.abs() > hit.r && dx.abs() < hit.cx && dy.abs() < hit.r;
            if can_dodge && !home.active() && dodge.ready(near, Instant::now()) {
                if let (Ok(Some(mon)), Ok(size)) = (pet.current_monitor(), pet.outer_size()) {
                    let work = mon.work_area();
                    if let Some(x) = crate::pet_place::dodge_target(
                        outer_pos.x,
                        size.width as i32,
                        work.position.x,
                        work.size.width as i32,
                        dx < 0.,
                    ) {
                        let target = tauri::PhysicalPosition::new(x, outer_pos.y);
                        if target != outer_pos && pet.set_position(target).is_ok() {
                            home.remember(outer_pos, target);
                        }
                    }
                }
            }
            let ignore = !inside;
            if last_ignore != Some(ignore) {
                let _ = pet.set_ignore_cursor_events(ignore);
                last_ignore = Some(ignore);
            }
        }
    });
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(lp_point: *mut Point) -> i32;
}

fn cursor_pos() -> (f64, f64) {
    let mut pt = Point { x: 0, y: 0 };
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x as f64, pt.y as f64)
}

#[derive(Default)]
struct Dodge {
    entered: Option<Instant>,
    cooldown: Option<Instant>,
}

impl Dodge {
    fn ready(&mut self, near: bool, now: Instant) -> bool {
        if !near || self.cooldown.is_some_and(|end| now < end) {
            self.entered = None;
            return false;
        }
        if now.duration_since(*self.entered.get_or_insert(now)) < Duration::from_millis(550) {
            return false;
        }
        self.entered = None;
        self.cooldown = Some(now + Duration::from_secs(5));
        true
    }
}

#[test]
fn dodge_respects_hover_and_monitor_edges() {
    let mut d = Dodge::default();
    let t = Instant::now();
    assert!(!d.ready(true, t));
    assert!(!d.ready(false, t + Duration::from_millis(500)));
    assert!(!d.ready(true, t + Duration::from_secs(1)));
    assert!(d.ready(true, t + Duration::from_secs(2)));
    assert!(!d.ready(true, t + Duration::from_secs(3)));
    assert_eq!(
        crate::pet_place::dodge_target(-200, 200, -1920, 1920, true),
        Some(-400)
    );
    assert_eq!(
        crate::pet_place::dodge_target(0, 200, 0, 1920, false),
        Some(200)
    );
}

pub(crate) fn dodge_allowed(
    dodge: bool,
    click_through: bool,
    locked: bool,
    interacting: bool,
    masked: bool,
    visible: bool,
) -> bool {
    dodge && click_through && !locked && !interacting && !masked && visible
}

#[test]
fn lock_or_disabled_dodge_cancels_pending_move() {
    assert!(!dodge_allowed(true, true, true, false, false, true));
    assert!(!dodge_allowed(false, true, false, false, false, true));
    assert!(!dodge_allowed(true, false, false, false, false, true));
    assert!(!dodge_allowed(true, true, false, true, false, true));
    assert!(!dodge_allowed(true, true, false, false, true, true));
    assert!(dodge_allowed(true, true, false, false, false, true));
    let mut home = ReturnHome::default();
    home.remember(
        tauri::PhysicalPosition::new(-400, 20),
        tauri::PhysicalPosition::new(-200, 20),
    );
    home.clear();
    assert!(!home.active());
}
