use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    BUDGET, IndexingWait, LONGEST_DELAY, Plan, TaskPoll, TaskSource, TaskState, follow, task_id,
};
use crate::Error;

/// Answers `pending` for the first `pending` polls of a task, then `done`.
#[derive(Clone)]
struct Scripted {
    pending: usize,
    polls: Arc<AtomicUsize>,
}

impl Scripted {
    fn new(pending: usize) -> Self {
        Self {
            pending,
            polls: Arc::new(AtomicUsize::new(0)),
        }
    }
}

impl TaskSource for Scripted {
    const PROVIDER: &'static str = "Scripted";
    const TASK_FIELD: &'static str = "uid";

    async fn status(&self, _index: &str, _task: u64) -> Result<Value, Error> {
        let polls = self.polls.fetch_add(1, Ordering::SeqCst);
        let status = if polls < self.pending {
            "pending"
        } else {
            "done"
        };
        Ok(json!({ "status": status }))
    }

    fn state(status: &str) -> TaskState {
        match status {
            "pending" => TaskState::Pending,
            "done" => TaskState::Done,
            _ => TaskState::Unknown,
        }
    }
}

// Tokio's paused clock advances only by the requested sleeps, so these
// durations are exact on any machine.
#[tokio::test(start_paused = true)]
async fn a_task_is_followed_on_the_polling_schedule() {
    let started = tokio::time::Instant::now();
    let source = Scripted::new(3);
    follow(&source, "articles", 1).await.unwrap();
    assert_eq!(source.polls.load(Ordering::SeqCst), 4);
    assert_eq!(started.elapsed(), Duration::from_millis(10 + 20 + 40));
}

#[tokio::test(start_paused = true)]
async fn a_task_that_stays_pending_fails_after_112_polls() {
    let started = tokio::time::Instant::now();
    let source = Scripted::new(usize::MAX);
    let error = follow(&source, "articles", 1).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Scripted indexing task exceeded")
    );
    assert_eq!(source.polls.load(Ordering::SeqCst), 112);
    assert_eq!(started.elapsed(), Duration::from_millis(9_920));
}

#[test]
fn an_accepted_write_names_its_task() {
    assert_eq!(task_id::<Scripted>(&json!({"uid": 7})).unwrap(), 7);
    let error = task_id::<Scripted>(&json!({})).unwrap_err();
    assert!(error.to_string().contains("Scripted response omitted uid"));
}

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
    // 10 + 20 + 40 ms, 19 delays of 50 ms (1,020 ms), then 89 delays of
    // 100 ms: 9,920 ms; one more 100 ms step would exceed 10 s.
    assert_eq!(total, Duration::from_millis(9_920));
    assert_eq!(polls, 111);
    assert_eq!(poll.next_delay(), None);
}

#[test]
fn polls_come_every_hundred_milliseconds_once_a_second_is_spent() {
    let after = |waited: u64| {
        let mut poll = TaskPoll {
            budget: BUDGET,
            waited: Duration::from_millis(waited),
            next: Some(LONGEST_DELAY),
        };
        assert_eq!(poll.next_delay(), Some(Duration::from_millis(50)));
        poll.next_delay().unwrap().as_millis()
    };
    assert_eq!(after(949), 50);
    assert_eq!(after(950), 100);
    assert_eq!(after(5_000), 100);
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
