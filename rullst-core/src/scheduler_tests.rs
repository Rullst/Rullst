//! Unit tests for scheduler task loops and their failure handling.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn task_for_test<F, Fut>(handler: F) -> ScheduledTask
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    Scheduler::new()
        .task("* * * * *", handler)
        .unwrap()
        .tasks
        .remove(0)
}

#[test]
fn scheduler_start_without_runtime_is_fallible() {
    let result = Scheduler::new().start();
    assert!(matches!(result, Err(SchedulerError::RuntimeUnavailable)));
}

#[test]
fn invalid_cron_is_rejected() {
    let result = Scheduler::new().task("invalid cron", || async {});
    assert!(matches!(result, Err(SchedulerError::InvalidCron(_, _))));
}

#[tokio::test]
async fn handler_timeout_is_typed_and_contained() {
    let task = task_for_test(|| async {
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    let (_shutdown_tx, mut shutdown) = watch::channel(false);
    let result = execute_handler(&task, Duration::from_millis(5), &mut shutdown).await;

    assert!(matches!(
        result,
        Err(SchedulerError::TaskTimedOut { timeout_ms: 5, .. })
    ));
}

#[tokio::test]
async fn handler_panic_is_typed_and_does_not_escape() {
    let task = task_for_test(|| async { panic!("test panic") });
    let (_shutdown_tx, mut shutdown) = watch::channel(false);
    let result = execute_handler(&task, Duration::from_secs(1), &mut shutdown).await;

    assert!(matches!(result, Err(SchedulerError::TaskPanicked { .. })));
}

#[tokio::test]
async fn explicit_shutdown_terminates_sleeping_loops() {
    let scheduler = Scheduler::new().task("* * * * *", || async {}).unwrap();
    let handle = scheduler.start().unwrap();
    // Far below the minute the loop sleeps, with room for a stalled runner.
    let result = tokio::time::timeout(Duration::from_secs(2), handle.shutdown()).await;

    assert!(result.is_ok());
    assert!(result.unwrap().is_ok());
}

#[tokio::test]
async fn shutdown_aborts_current_handler() {
    let task = task_for_test(|| async {
        std::future::pending::<()>().await;
    });
    let (shutdown_tx, mut shutdown) = watch::channel(false);
    let execution = tokio::spawn(async move {
        execute_handler(&task, Duration::from_secs(60), &mut shutdown).await
    });
    tokio::task::yield_now().await;
    shutdown_tx.send(true).unwrap();

    assert!(matches!(
        execution.await.unwrap().unwrap(),
        ExecutionStatus::ShutDown
    ));
}

#[tokio::test]
async fn task_loop_never_overlaps_slow_executions() {
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));
    let executions = Arc::new(AtomicUsize::new(0));
    let active_for_handler = Arc::clone(&active);
    let maximum_for_handler = Arc::clone(&maximum);
    let executions_for_handler = Arc::clone(&executions);
    let handler: ScheduledHandler = Arc::new(Box::new(move || {
        let active = Arc::clone(&active_for_handler);
        let maximum = Arc::clone(&maximum_for_handler);
        let executions = Arc::clone(&executions_for_handler);
        Box::pin(async move {
            let running = active.fetch_add(1, Ordering::SeqCst) + 1;
            maximum.fetch_max(running, Ordering::SeqCst);
            executions.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(1_100)).await;
            active.fetch_sub(1, Ordering::SeqCst);
        })
    }));
    let task = ScheduledTask {
        label: "every second".to_string(),
        schedule: TaskSchedule::EverySecond,
        handler,
        deferral: None,
    };
    let (shutdown_tx, shutdown) = watch::channel(false);
    let (errors_tx, mut errors) = error_buffer(ERROR_BUFFER_CAPACITY, "test");
    let task_loop = tokio::spawn(run_task_loop(
        task,
        Duration::from_secs(5),
        SchedulerFailurePolicy::Continue,
        shutdown,
        errors_tx,
    ));

    tokio::time::sleep(Duration::from_millis(2_300)).await;
    shutdown_tx.send(true).unwrap();
    task_loop.await.unwrap();

    assert!(executions.load(Ordering::SeqCst) >= 1);
    assert_eq!(maximum.load(Ordering::SeqCst), 1);
    assert!(errors.try_next().is_none());
}

#[tokio::test]
async fn aborting_execution_drops_the_handler_future() {
    struct Dropped(Arc<AtomicBool>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let started = Arc::new(AtomicBool::new(false));
    let dropped = Arc::new(AtomicBool::new(false));
    let started_for_handler = Arc::clone(&started);
    let dropped_for_handler = Arc::clone(&dropped);
    let task = task_for_test(move || {
        let started = Arc::clone(&started_for_handler);
        let dropped = Arc::clone(&dropped_for_handler);
        async move {
            let _drop_guard = Dropped(dropped);
            started.store(true, Ordering::SeqCst);
            std::future::pending::<()>().await;
        }
    });
    let (_shutdown_tx, mut shutdown) = watch::channel(false);
    let outer = tokio::spawn(async move {
        execute_handler(&task, Duration::from_secs(60), &mut shutdown).await
    });
    while !started.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }
    outer.abort();
    let _ = outer.await;
    // Generous for a stalled runner; the drop follows the abort at once.
    tokio::time::timeout(Duration::from_secs(5), async {
        while !dropped.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[test]
fn deferrable_tasks_start_at_the_next_window_and_plain_tasks_at_the_tick() {
    let deferral = ScheduleDeferral::within(Duration::from_secs(12 * 3_600))
        .unwrap()
        .window(TimeWindow::daily(0, 0, 6, 0).unwrap())
        .unwrap();
    let mut scheduler = Scheduler::new()
        .task("0 * * * *", || async {})
        .unwrap()
        .deferrable_task("0 18 * * *", deferral, || async {})
        .unwrap();
    let deferred = scheduler.tasks.remove(1);
    let plain = scheduler.tasks.remove(0);
    assert!(
        Scheduler::new()
            .deferrable_task(
                "bad",
                ScheduleDeferral::within(Duration::ZERO).unwrap(),
                || async {}
            )
            .is_err()
    );

    let tick: Timestamp = "2026-10-08T18:00:00Z".parse().unwrap();
    let midnight: Timestamp = "2026-10-09T00:00:00Z".parse().unwrap();
    assert_eq!(deferred_start(&deferred, tick), Some(midnight));
    assert_eq!(deferred_start(&plain, tick), None);
}

#[tokio::test]
async fn builder_options_keep_the_registered_tasks() {
    // A zero timeout set after registering a task still fails the start.
    let rejected = Scheduler::new()
        .task("* * * * *", || async {})
        .unwrap()
        .with_task_timeout(Duration::ZERO)
        .start();
    assert!(matches!(
        rejected,
        Err(SchedulerError::InvalidConfiguration(_))
    ));

    // A task registered before the stop policy runs once and stops.
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    let mut handle = super::contract_tests::every_second(Duration::from_secs(5), move || {
        counted.fetch_add(1, Ordering::SeqCst);
        async { panic!("scheduled task failure") }
    })
    .with_failure_policy(SchedulerFailurePolicy::StopTask)
    .start()
    .unwrap();
    let failure = tokio::time::timeout(Duration::from_secs(5), handle.next_error())
        .await
        .expect("the task fails within the deadline");
    assert!(matches!(failure, Some(SchedulerError::TaskPanicked { .. })));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    drop(handle);
}

#[tokio::test]
async fn ticks_wait_for_their_time() {
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    let handle = super::contract_tests::every_second(Duration::from_secs(5), move || {
        counted.fetch_add(1, Ordering::SeqCst);
        async {}
    })
    .start()
    .unwrap();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    drop(handle);
    let runs = runs.load(Ordering::SeqCst);
    assert!(runs <= 3, "{runs} runs in 1.5 seconds");
}

#[cfg(feature = "test-util")]
#[test]
fn the_test_hook_reports_the_scheduler_occurrences() {
    use super::__test_hooks::cron_next_after;
    // 2026-11-17T10:14:30Z, a Tuesday; the next Monday 09:00 is the 23rd.
    assert_eq!(
        cron_next_after("0 9 * * 1", 1_794_910_470_000),
        Ok(Some(1_795_424_400_000))
    );
    assert_eq!(cron_next_after("0 0 31 2 *", 0), Ok(None));
    assert!(cron_next_after("0 9 * * 8", 0).is_err());
    assert!(cron_next_after("* * * * *", i64::MAX).is_err());
}

/// A tick five hours away on the wall clock, after `steps` changes that clock
/// during the first sleep. Returns the monotonic time the wait took.
async fn wait_across(step: jiff::SignedDuration) -> Duration {
    let started = tokio::time::Instant::now();
    let base = Timestamp::now();
    let now = || {
        let elapsed = started.elapsed();
        let wall = base + elapsed;
        if elapsed.is_zero() { wall } else { wall + step }
    };
    let (_running, mut shutdown) = watch::channel(false);
    let target = base + jiff::SignedDuration::from_hours(5);
    assert!(wait_until_on(now, target, &mut shutdown).await);
    started.elapsed()
}

#[tokio::test(start_paused = true)]
async fn a_wait_notices_wall_clock_changes_within_one_check() {
    let hour = Duration::from_secs(3_600);
    let slack = Duration::from_secs(1);
    // The host slept four hours, or the clock was set four hours forward.
    let forward = wait_across(jiff::SignedDuration::from_hours(4)).await;
    assert!(forward >= hour && forward < hour + slack, "{forward:?}");
    // Past the tick already: the run starts at the next reading.
    let past = wait_across(jiff::SignedDuration::from_hours(9)).await;
    assert!(
        past >= CLOCK_CHECK && past < CLOCK_CHECK + slack,
        "{past:?}"
    );
    let steady = wait_across(jiff::SignedDuration::ZERO).await;
    assert!(
        steady >= hour * 5 && steady < hour * 5 + slack,
        "{steady:?}"
    );
    let back = wait_across(jiff::SignedDuration::from_hours(-2)).await;
    assert!(back >= hour * 7 && back < hour * 7 + slack, "{back:?}");
}
