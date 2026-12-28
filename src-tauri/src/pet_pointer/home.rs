use std::time::{Duration, Instant};
type Point = tauri::PhysicalPosition<i32>;
type Size = tauri::PhysicalSize<u32>;

#[derive(Default)]
pub(super) struct ReturnHome {
    route: Option<(Point, Point)>,
    clear_since: Option<Instant>,
}

impl ReturnHome {
    pub fn remember(&mut self, from: Point, to: Point) {
        self.route = Some((from, to));
        self.pause();
    }

    pub fn active(&self) -> bool {
        self.route.is_some()
    }

    pub fn pause(&mut self) {
        self.clear_since = None;
    }

    pub fn clear(&mut self) {
        self.route = None;
        self.pause();
    }

    pub fn poll(
        &mut self,
        current: Point,
        size: Size,
        cursor: (f64, f64),
        now: Instant,
    ) -> Option<Point> {
        let (origin, target) = self.route?;
        // A drag or a display change supersedes the temporary displacement.
        if current != target {
            self.route = None;
            return None;
        }
        let over = |p: Point| {
            (p.x as f64..p.x as f64 + size.width as f64).contains(&cursor.0)
                && (p.y as f64..p.y as f64 + size.height as f64).contains(&cursor.1)
        };
        if over(origin) || over(target) {
            self.pause();
            return None;
        }
        if now.duration_since(*self.clear_since.get_or_insert(now)) < Duration::from_secs(2) {
            return None;
        }
        self.route = None;
        Some(origin)
    }
}

pub(super) fn fits(p: Point, size: Size, corner: Point, area: Size) -> bool {
    p.x >= corner.x
        && p.y >= corner.y
        && p.x as i64 + size.width as i64 <= corner.x as i64 + area.width as i64
        && p.y as i64 + size.height as i64 <= corner.y as i64 + area.height as i64
}

#[test]
fn waits_until_both_positions_clear_and_respects_drag() {
    let mut home = ReturnHome::default();
    let from = Point::new(-400, 20);
    let to = Point::new(-200, 20);
    let size = Size::new(200, 240);
    let t = Instant::now();
    let at = |s| t + Duration::from_secs(s);
    home.remember(from, to);
    assert_eq!(home.poll(to, size, (1., 0.), at(0)), None);
    assert_eq!(home.poll(to, size, (-330., 90.), at(2)), None);
    assert_eq!(home.poll(to, size, (-50., 90.), at(5)), None);
    assert_eq!(home.poll(to, size, (1., 0.), at(6)), None);
    assert_eq!(home.poll(to, size, (1., 0.), at(8)), Some(from));
    home.remember(from, to);
    assert_eq!(home.poll(Point::new(-100, 10), size, (1., 0.), at(9)), None);
    assert!(!home.active());
    assert!(fits(from, size, Point::new(-800, 0), Size::new(800, 600)));
    assert!(!fits(from, size, Point::new(0, 0), Size::new(800, 600)));
}
