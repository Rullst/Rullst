use super::*;

#[test]
fn polls_start_at_ten_milliseconds_and_double_up_to_fifty() {
    let mut poll = TaskPoll::default();
    let delays: Vec<u64> = (0..7)
        .map(|_| poll.next_delay().unwrap().as_millis() as u64)
        .collect();
    assert_eq!(delays, [10, 20, 40, 50, 50, 50, 50]);
}

#[test]
fn the_schedule_stops_at_the_ten_second_budget() {
    let mut poll = TaskPoll::default();
    let mut total = Duration::ZERO;
    let mut polls = 0;
    while let Some(delay) = poll.next_delay() {
        total += delay;
        polls += 1;
    }
    // 10 + 20 + 40 ms, then 198 delays of 50 ms: 9,970 ms; one more 50 ms
    // step would exceed 10 s.
    assert_eq!(total, Duration::from_millis(9_970));
    assert_eq!(polls, 201);
    assert_eq!(poll.next_delay(), None);
}

#[test]
fn a_delay_that_ends_exactly_at_the_budget_is_still_taken() {
    let mut poll = TaskPoll::with_budget(Duration::from_millis(30));
    assert_eq!(poll.next_delay(), Some(Duration::from_millis(10)));
    assert_eq!(poll.next_delay(), Some(Duration::from_millis(20)));
    assert_eq!(poll.next_delay(), None);
}

#[test]
fn background_watchers_are_bounded_and_fall_back_to_waiting() {
    assert!(matches!(IndexingWait::Wait.plan(), Plan::Inline));
    assert!(IndexingWait::Wait.waits());
    let background = IndexingWait::background(2);
    assert!(!background.waits());
    let first = background.plan();
    let second = background.plan();
    assert!(matches!(first, Plan::Background(_)));
    assert!(matches!(second, Plan::Background(_)));
    assert!(matches!(background.plan(), Plan::Inline));
    drop(first);
    assert!(matches!(background.plan(), Plan::Background(_)));
    assert!(matches!(IndexingWait::background(0).plan(), Plan::Inline));
}
