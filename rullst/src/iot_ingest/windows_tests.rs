#![allow(clippy::unwrap_used)]
use super::*;

const WINDOW: Duration = Duration::from_secs(60);

fn full(capacity: usize, start: Instant, step: Duration) -> RateWindows {
    let mut windows = RateWindows::new(2, WINDOW, capacity);
    for n in 0..capacity {
        let at = start + step * u32::try_from(n).unwrap();
        assert_eq!(windows.admit(&format!("device-{n}"), at), Ok(()));
    }
    windows
}

#[test]
fn a_refusal_at_the_bound_looks_at_one_entry() {
    let start = Instant::now();
    let mut windows = full(1_000, start, Duration::ZERO);
    let before = windows.examined;
    for n in 0..500 {
        let retry = windows.admit(&format!("other-{}", n % 3), start + WINDOW / 2);
        assert_eq!(retry, Err(WINDOW));
    }
    assert_eq!(windows.examined - before, 500);
    // A tracked device looks at none.
    assert_eq!(windows.admit("device-7", start), Ok(()));
    assert_eq!(windows.admit("device-7", start), Err(WINDOW));
    assert_eq!(windows.examined - before, 500);
}

#[test]
fn windows_that_end_one_by_one_do_not_repeat_the_work() {
    // One window ends every millisecond while a refused device retries, and
    // the slots are taken by devices that never come back.
    let start = Instant::now();
    let step = Duration::from_millis(1);
    let capacity = 1_000;
    let mut windows = full(capacity, start, step);
    let before = windows.examined;
    let (mut calls, mut admitted) = (0, 0);
    for n in 0..capacity {
        let now = start + WINDOW + step * u32::try_from(n).unwrap();
        for attempt in 0..5 {
            calls += 1;
            let result = windows.admit(&format!("new-{n}-{attempt}"), now);
            // The slot whose window has just ended is found at once.
            assert_eq!(result.is_ok(), attempt == 0, "{n} {attempt}");
            admitted += usize::from(result.is_ok());
        }
    }
    assert_eq!(admitted, capacity);
    // One look per call, and one more after each start.
    assert_eq!(windows.examined - before, calls + admitted);
}

#[test]
fn every_slot_of_an_ended_window_is_found_whatever_the_order() {
    let start = Instant::now();
    let step = Duration::from_millis(1);
    let mut windows = full(8, start, step);
    // Three devices, not the oldest, start another window: their old starts
    // no longer stand for a slot.
    let later = start + WINDOW + Duration::from_secs(1);
    for id in ["device-6", "device-3", "device-0"] {
        assert_eq!(windows.admit(id, later), Ok(()));
    }
    for n in 0..5 {
        assert_eq!(windows.admit(&format!("new-{n}"), later), Ok(()), "{n}");
    }
    assert_eq!(windows.admit("new-5", later), Err(WINDOW));
    assert_eq!(windows.devices.len(), 8);
    // The restarted ones kept their windows.
    for id in ["device-6", "device-3", "device-0"] {
        assert_eq!(windows.admit(id, later), Ok(()));
        assert_eq!(windows.admit(id, later), Err(WINDOW));
    }
}

#[test]
fn starts_of_ended_windows_do_not_pile_up() {
    let start = Instant::now();
    let mut windows = full(100, start, Duration::ZERO);
    for round in 1..=20 {
        // Newest first, the order that leaves the most stale entries.
        for n in (0..100).rev() {
            let now = start + WINDOW * round;
            assert_eq!(windows.admit(&format!("device-{n}"), now), Ok(()));
            assert!(windows.starts.len() <= 101, "{}", windows.starts.len());
        }
        assert_eq!(windows.starts.len(), 100);
        assert_eq!(windows.devices.len(), 100);
    }
}

#[test]
fn a_clock_read_before_the_last_start_does_not_break_the_order() {
    let start = Instant::now();
    let mut windows = RateWindows::new(1, WINDOW, 2);
    let second = Duration::from_secs(1);
    assert_eq!(windows.admit("a", start + second), Ok(()));
    assert_eq!(windows.admit("b", start), Ok(()));
    // Both windows count from the later time.
    assert_eq!(windows.admit("c", start + WINDOW), Err(WINDOW));
    assert_eq!(windows.admit("b", start + WINDOW), Err(second));
    assert_eq!(windows.admit("c", start + WINDOW + second), Ok(()));
    assert_eq!(windows.admit("d", start + WINDOW + second), Ok(()));
}

#[test]
fn a_device_gets_its_whole_budget_again_when_its_window_ends() {
    let start = Instant::now();
    let mut windows = full(1, start, Duration::ZERO);
    assert_eq!(windows.admit("device-0", start), Ok(()));
    let last = start + WINDOW - Duration::from_nanos(1);
    let nanosecond = Duration::from_nanos(1);
    assert_eq!(windows.admit("device-0", last), Err(nanosecond));
    for _ in 0..2 {
        assert_eq!(windows.admit("device-0", start + WINDOW), Ok(()));
    }
    assert_eq!(windows.admit("device-0", start + WINDOW), Err(WINDOW));
}
