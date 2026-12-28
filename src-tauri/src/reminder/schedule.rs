use std::time::{Duration, Instant};

const AWAY: Duration = Duration::from_secs(300);
const NOTICE: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq)]
pub enum Event {
    Notice,
    Due,
    None,
}

#[derive(Default)]
pub struct Schedule {
    pub next: Option<Instant>,
    pub quiet_until: Option<i64>,
    pub away: bool,
    pub fullscreen: bool,
    remaining: Option<Duration>,
    interval: Duration,
    last_poll: Option<Instant>,
    warned: bool,
}

impl Schedule {
    pub fn configure(&mut self, minutes: u32, now: Instant) {
        self.interval = Duration::from_secs(minutes.clamp(5, 180) as u64 * 60);
        self.restart(now);
    }

    pub fn restart(&mut self, now: Instant) {
        self.schedule(now, self.interval);
    }

    fn schedule(&mut self, now: Instant, delay: Duration) {
        self.remaining = None;
        self.next = (!self.interval.is_zero() && !self.away && self.quiet_until.is_none())
            .then_some(now + delay);
        if self.fullscreen {
            self.remaining = self.next.take().map(|_| delay);
        }
        self.warned = delay <= NOTICE;
        self.last_poll = Some(now);
    }

    pub fn snooze(&mut self, minutes: u32, now: Instant) {
        self.schedule(now, Duration::from_secs(minutes.clamp(1, 180) as u64 * 60));
    }

    pub fn quiet(&mut self, until: Option<i64>, now: Instant) {
        if self.interval.is_zero() || self.quiet_until == until {
            return;
        }
        self.quiet_until = until;
        self.restart(now);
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
        } else if let Some(left) = self.remaining.take() {
            self.next = Some(now + left.max(NOTICE));
        }
    }

    // Wall time controls calendar deadlines only. Work intervals use monotonic time.
    pub fn poll(&mut self, now: Instant, unix: i64, idle: Option<u32>, notice: bool) -> Event {
        if self.interval.is_zero() {
            return Event::None;
        }
        let gap = self
            .last_poll
            .replace(now)
            .is_some_and(|last| now.duration_since(last) >= AWAY);
        let away = idle.map_or(self.away, |seconds| seconds >= AWAY.as_secs() as u32);
        let expired = self.quiet_until.is_some_and(|end| unix >= end);
        if expired {
            self.quiet_until = None;
        }
        if gap || expired || self.away != away {
            self.away = away;
            self.restart(now);
        }
        let Some(next) = self.next else {
            return Event::None;
        };
        if now >= next {
            self.restart(now);
            return Event::Due;
        }
        if notice && !self.warned && next.duration_since(now) <= NOTICE {
            self.warned = true;
            return Event::Notice;
        }
        Event::None
    }
}
