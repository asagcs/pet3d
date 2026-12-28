use super::work_hours::WorkPause;
use std::time::{Duration, Instant};

const AWAY: Duration = Duration::from_secs(300);
const NOTICE: Duration = Duration::from_secs(120);
const FOLLOW_UP: Duration = Duration::from_secs(180);

#[derive(Debug, PartialEq)]
pub enum Event {
    Notice,
    Due,
    FollowUp,
    None,
}

#[derive(Default)]
pub struct Schedule {
    pub next: Option<Instant>,
    pub quiet_until: Option<i64>,
    pub away: bool,
    pub fullscreen: bool,
    pub work_pause: Option<WorkPause>,
    remaining: Option<Duration>,
    interval: Duration,
    last_poll: Option<Instant>,
    last_unix: Option<i64>,
    warned: bool,
    follow_up_at: Option<Instant>,
    follow_up_enabled: bool,
}

impl Schedule {
    pub fn configure(&mut self, minutes: u32, now: Instant) {
        self.interval = Duration::from_secs(minutes.clamp(5, 180) as u64 * 60);
        self.cancel_follow_up();
        self.restart(now);
    }

    pub fn restart(&mut self, now: Instant) {
        self.cancel_follow_up();
        self.schedule(now, self.interval);
    }

    fn blocked(&self) -> bool {
        self.away || self.quiet_until.is_some() || self.work_pause.is_some()
    }

    fn schedule(&mut self, now: Instant, delay: Duration) {
        self.remaining = None;
        self.next = (!self.interval.is_zero() && !self.blocked()).then_some(now + delay);
        if self.fullscreen {
            self.remaining = self.next.take().map(|_| delay);
        }
        self.warned = delay <= NOTICE;
        self.last_poll = Some(now);
    }

    pub fn snooze(&mut self, minutes: u32, now: Instant) {
        self.cancel_follow_up();
        self.schedule(now, Duration::from_secs(minutes.clamp(1, 180) as u64 * 60));
    }

    pub fn quiet(&mut self, until: Option<i64>, now: Instant) {
        if self.interval.is_zero() || self.quiet_until == until {
            return;
        }
        self.quiet_until = until;
        self.restart(now);
    }

    pub fn set_follow_up(&mut self, enabled: bool) {
        self.follow_up_enabled = enabled;
        if !enabled {
            self.cancel_follow_up();
        }
    }

    pub fn cancel_follow_up(&mut self) {
        self.follow_up_at = None;
    }

    // Preserve progress during a presentation. Leave time to finish work on exit.
    pub fn set_fullscreen(&mut self, active: bool, now: Instant) {
        if self.fullscreen == active {
            return;
        }
        self.fullscreen = active;
        if active {
            self.remaining = self
                .next
                .take()
                .map(|end| end.saturating_duration_since(now));
        } else if self.blocked() {
            self.remaining = None;
            self.next = None;
        } else if let Some(left) = self.remaining.take() {
            self.next = Some(now + left.max(NOTICE));
        } else if !self.interval.is_zero() {
            self.schedule(now, self.interval);
        }
    }

    pub fn set_work_pause(&mut self, pause: Option<WorkPause>, now: Instant) {
        if self.work_pause == pause {
            return;
        }
        self.work_pause = pause;
        self.cancel_follow_up();
        if pause.is_some() {
            self.next = None;
            self.remaining = None;
            self.warned = false;
        } else if !self.blocked() && !self.interval.is_zero() {
            self.schedule(now, self.interval);
        }
    }

    // Wall time controls calendar deadlines only. Work intervals use monotonic time.
    pub fn poll(
        &mut self,
        now: Instant,
        unix: i64,
        idle: Option<u32>,
        notice: bool,
        work_pause: Option<WorkPause>,
        follow_up: bool,
    ) -> Event {
        self.set_follow_up(follow_up);
        if self.interval.is_zero() {
            self.cancel_follow_up();
            return Event::None;
        }
        let gap = self
            .last_poll
            .is_some_and(|last| now.duration_since(last) >= AWAY);
        let jumped = self.last_unix.is_some_and(|last| {
            if unix < 1_000_000_000 || last < 1_000_000_000 {
                return false;
            }
            let wall = unix - last;
            let mono = self
                .last_poll
                .map(|prev| now.duration_since(prev).as_secs() as i64)
                .unwrap_or(0);
            (wall - mono).abs() > 60
        });
        self.last_poll = Some(now);
        self.last_unix = Some(unix);
        let away = idle.map_or(self.away, |seconds| seconds >= AWAY.as_secs() as u32);
        let expired = self.quiet_until.is_some_and(|end| unix >= end);
        if expired {
            self.quiet_until = None;
        }
        if gap || jumped || expired || self.away != away {
            self.away = away;
            self.set_work_pause(work_pause, now);
            self.restart(now);
            return Event::None;
        }
        if self.work_pause != work_pause {
            self.set_work_pause(work_pause, now);
        }
        if self.blocked() || self.fullscreen {
            self.cancel_follow_up();
            return Event::None;
        }
        if let Some(at) = self.follow_up_at {
            if now >= at {
                self.follow_up_at = None;
                return Event::FollowUp;
            }
        }
        let Some(next) = self.next else {
            return Event::None;
        };
        if now >= next {
            self.schedule(now, self.interval);
            if self.follow_up_enabled {
                self.follow_up_at = Some(now + FOLLOW_UP);
            }
            return Event::Due;
        }
        if notice && !self.warned && next.duration_since(now) <= NOTICE {
            self.warned = true;
            return Event::Notice;
        }
        Event::None
    }
}
