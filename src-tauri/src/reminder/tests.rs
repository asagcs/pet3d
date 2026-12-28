use super::schedule::{Event, Schedule};
use std::time::{Duration, Instant};

fn timer() -> (Schedule, Instant) {
    let now = Instant::now();
    let mut s = Schedule::default();
    s.configure(5, now);
    (s, now)
}

#[test]
fn notice_once_then_due_once() {
    let (mut s, t) = timer();
    let mut poll = |sec| s.poll(t + Duration::from_secs(sec), 0, Some(0), true, None, false);
    assert_eq!(poll(179), Event::None);
    assert_eq!(poll(180), Event::Notice);
    assert_eq!(poll(185), Event::None);
    assert_eq!(poll(300), Event::Due);
    assert_eq!(poll(305), Event::None);
}

#[test]
fn due_fires_within_one_poll_and_sleep_does_not_burst() {
    let (mut s, t) = timer();
    let due = s.next.unwrap();
    let mut now = t + Duration::from_millis(1700);
    loop {
        now += Duration::from_secs(5);
        if s.poll(now, 0, Some(0), false, None, false) == Event::Due {
            assert!(now.duration_since(due) <= Duration::from_secs(6));
            break;
        }
    }
    now += Duration::from_secs(8 * 3600);
    assert_eq!(s.poll(now, 0, Some(0), false, None, false), Event::None);
    assert_eq!(s.poll(now + Duration::from_secs(5), 0, Some(0), false, None, false), Event::None);
}

#[test]
fn away_beats_due_and_return_gets_full_interval() {
    let (mut s, t) = timer();
    s.poll(t + Duration::from_secs(295), 0, Some(295), false, None, false);
    assert_eq!(
        s.poll(t + Duration::from_secs(300), 0, Some(300), true, None, false),
        Event::None
    );
    assert!(s.away && s.next.is_none());
    s.poll(t + Duration::from_secs(305), 0, None, true, None, false);
    assert!(s.away);
    s.poll(t + Duration::from_secs(310), 0, Some(0), true, None, false);
    assert_eq!(s.next, Some(t + Duration::from_secs(610)));
}

#[test]
fn sleep_does_not_replay_missed_deadline() {
    let (mut s, t) = timer();
    let wake = t + Duration::from_secs(3600);
    assert_eq!(s.poll(wake, 3600, Some(0), true, None, false), Event::None);
    assert_eq!(s.next, Some(wake + Duration::from_secs(300)));
}

#[test]
fn quiet_survives_settings_and_snooze_then_expires_while_away() {
    let (mut s, t) = timer();
    s.quiet(Some(1800), t);
    s.configure(10, t);
    s.snooze(1, t);
    assert!(s.next.is_none());
    s.poll(t, 1800, Some(500), true, None, false);
    assert!(s.quiet_until.is_none() && s.next.is_none());
    s.poll(t, 1805, Some(0), true, None, false);
    assert_eq!(s.next, Some(t + Duration::from_secs(600)));
}

#[test]
fn resume_and_disabled_timer() {
    let (mut s, t) = timer();
    s.quiet(Some(500), t);
    s.quiet(None, t);
    assert_eq!(s.next, Some(t + Duration::from_secs(300)));
    let mut disabled = Schedule::default();
    disabled.snooze(10, t);
    disabled.quiet(Some(500), t);
    assert!(disabled.next.is_none() && disabled.quiet_until.is_none());
}

#[test]
fn snooze_uses_short_deadline_then_normal_interval() {
    let (mut s, t) = timer();
    s.snooze(1, t);
    assert_eq!(
        s.poll(t + Duration::from_secs(55), 55, Some(0), true, None, false),
        Event::None
    );
    assert_eq!(
        s.poll(t + Duration::from_secs(60), 60, Some(0), true, None, false),
        Event::Due
    );
    assert_eq!(s.next, Some(t + Duration::from_secs(360)));
}

#[test]
fn previous_settings_keep_custom_interval() {
    use crate::config::Settings;
    let mut old = serde_json::to_value(Settings::default()).unwrap();
    let reminder = old["reminder"].as_object_mut().unwrap();
    reminder.remove("detectIdle");
    reminder.remove("advanceNotice");
    reminder.insert("intervalMinutes".into(), serde_json::json!(27));
    old["pet"].as_object_mut().unwrap().remove("flirtyDialogue");
    old["pet"].as_object_mut().unwrap().remove("chat");
    old["pet"]["renderMode"] = serde_json::json!("3d");
    let loaded: Settings = serde_json::from_value(old).unwrap();
    let migrated = serde_json::to_value(&loaded).unwrap();
    assert!(migrated["pet"].get("renderMode").is_none());
    assert!(loaded.pet.flirty_dialogue);
    assert_eq!((loaded.pet.chat.start, loaded.pet.chat.end, loaded.pet.chat.interval), (6, 23, 20));
    assert!(!loaded.pet.chat.greetings_only);
    assert_eq!(loaded.reminder.interval_minutes, 27);
    assert!(loaded.reminder.detect_idle && loaded.reminder.advance_notice);
}

#[test]
fn fullscreen_defers_due_and_gives_exit_grace() {
    let (mut s, t) = timer();
    let end = t + Duration::from_secs(300);
    s.poll(end - Duration::from_secs(5), 295, Some(0), true, None, false);
    s.set_fullscreen(true, end);
    assert_eq!(s.poll(end, 300, Some(0), true, None, false), Event::None);
    assert!(s.next.is_none());
    s.set_fullscreen(false, end + Duration::from_secs(30));
    assert_eq!(s.next, Some(end + Duration::from_secs(150)));
}

#[test]
fn fullscreen_cannot_override_quiet_or_away() {
    let (mut s, t) = timer();
    s.set_fullscreen(true, t);
    s.quiet(Some(1800), t);
    s.set_fullscreen(false, t);
    assert!(s.next.is_none());
    s.set_fullscreen(true, t);
    s.poll(t, 1800, Some(500), true, None, false);
    s.set_fullscreen(false, t);
    assert!(s.next.is_none());
    s.poll(t, 1805, Some(0), true, None, false);
    assert_eq!(s.next, Some(t + Duration::from_secs(300)));
}

#[test]
fn lunch_clears_round_and_resume_starts_full_interval() {
    use super::work_hours::WorkPause;
    let (mut s, t) = timer();
    s.poll(t + Duration::from_secs(60), 60, Some(0), true, None, false);
    assert_eq!(
        s.poll(
            t + Duration::from_secs(65),
            65,
            Some(0),
            true,
            Some(WorkPause::Lunch),
            false
        ),
        Event::None
    );
    assert!(s.next.is_none());
    s.poll(t + Duration::from_secs(70), 70, Some(0), true, None, false);
    assert_eq!(s.next, Some(t + Duration::from_secs(370)));
    s.quiet(Some(900), t + Duration::from_secs(70));
    s.poll(
        t + Duration::from_secs(75),
        75,
        Some(0),
        true,
        Some(WorkPause::Lunch),
        false,
    );
    s.poll(t + Duration::from_secs(80), 80, Some(0), true, None, false);
    assert!(s.next.is_none() && s.quiet_until == Some(900));
}

#[test]
fn follow_up_fires_once_and_cancels_on_pause() {
    let (mut s, t) = timer();
    s.poll(t + Duration::from_secs(295), 295, Some(0), false, None, true);
    assert_eq!(
        s.poll(t + Duration::from_secs(300), 300, Some(0), false, None, true),
        Event::Due
    );
    assert_eq!(
        s.poll(t + Duration::from_secs(480), 480, Some(0), false, None, true),
        Event::FollowUp
    );
    assert_eq!(
        s.poll(t + Duration::from_secs(485), 485, Some(0), false, None, true),
        Event::None
    );
    let (mut paused, t) = timer();
    paused.poll(t + Duration::from_secs(295), 295, Some(0), false, None, true);
    paused.poll(t + Duration::from_secs(300), 300, Some(0), false, None, true);
    paused.quiet(Some(900), t + Duration::from_secs(310));
    assert_eq!(
        paused.poll(t + Duration::from_secs(490), 490, Some(0), false, None, true),
        Event::None
    );
}
