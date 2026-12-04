use std::time::{Duration, SystemTime, UNIX_EPOCH};
use studio_core::countdown::Countdown;

fn at(now: SystemTime, secs: u64) -> Countdown {
    Countdown { target: now + Duration::from_secs(secs) }
}

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_000_000)
}

#[test]
fn ninety_seconds() {
    assert_eq!(at(now(), 90).display(now()), "01:30");
}

#[test]
fn past_target_is_zero() {
    let c = Countdown { target: now() - Duration::from_secs(10) };
    assert_eq!(c.display(now()), "00:00");
    assert_eq!(c.remaining(now()), Duration::ZERO);
}

#[test]
fn over_one_hour() {
    assert_eq!(at(now(), 3661).display(now()), "01:01:01");
}

#[test]
fn exactly_one_hour() {
    assert_eq!(at(now(), 3600).display(now()), "01:00:00");
}

#[test]
fn fifty_nine_seconds() {
    assert_eq!(at(now(), 59).display(now()), "00:59");
}

#[test]
fn target_equal_to_now() {
    assert_eq!(at(now(), 0).display(now()), "00:00");
}

#[test]
fn clock_before_epoch_does_not_panic() {
    let early = UNIX_EPOCH - Duration::from_secs(1000);
    let c = Countdown { target: UNIX_EPOCH + Duration::from_secs(4_000_000_000) };
    let _ = c.display(early);
    assert!(c.remaining(early) > Duration::ZERO);
}

#[test]
fn now_before_target_gives_remaining() {
    let c = at(now(), 90);
    assert_eq!(c.display(now() - Duration::from_secs(10)), "01:40");
}

#[test]
fn sub_second_rounds_up() {
    let c = Countdown { target: now() + Duration::from_millis(500) };
    assert_eq!(c.display(now()), "00:01");
}

#[test]
fn just_under_one_hour_rounds_up_to_hour() {
    let c = Countdown { target: now() + Duration::from_millis(3_599_500) };
    assert_eq!(c.display(now()), "01:00:00");
}

#[test]
fn just_under_one_minute_rounds_up_to_minute() {
    let c = Countdown { target: now() + Duration::from_millis(59_500) };
    assert_eq!(c.display(now()), "01:00");
}
