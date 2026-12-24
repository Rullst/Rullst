#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use futures_util::poll;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const LONG: Duration = Duration::from_secs(20);

fn queue(places: usize) -> &'static WorkQueue {
    Box::leak(Box::new(WorkQueue::new("work-queue-test", places)))
}

/// Takes one place of `queue` until the sender is dropped.
fn hold(queue: &'static WorkQueue) -> Sender<()> {
    let (release, released) = channel::<()>();
    let (started, has_started) = channel();
    queue.submit(
        0,
        Box::new(move || {
            started.send(()).unwrap();
            let _ = released.recv();
        }),
    );
    has_started.recv_timeout(LONG).unwrap();
    release
}

async fn answer<T>(call: impl Future<Output = Option<T>>) -> Option<T> {
    tokio::time::timeout(LONG, call)
        .await
        .expect("no answer in 20 s")
}

/// Waits until no thread of `queue` runs.
async fn idle(queue: &'static WorkQueue) {
    for _ in 0..2_000 {
        if queue.lock().threads == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("a thread still runs");
}

#[tokio::test]
async fn a_caller_that_is_not_polled_holds_up_nobody() {
    let queue = queue(2);
    let held = [hold(queue), hold(queue)];
    let mut first = pin!(queue.run(0, |_| 1));
    let mut second = pin!(queue.run(0, |_| 2));
    assert!(poll!(&mut first).is_pending());
    assert!(poll!(&mut second).is_pending());
    drop(held);
    // Both are older and wait for a place, and nothing polls them here.
    assert_eq!(answer(queue.run(0, |_| 3)).await, Some(3));
    assert_eq!(
        (answer(first).await, answer(second).await),
        (Some(1), Some(2))
    );
    idle(queue).await;
}

/// Submits one work per weight behind a held place; the order they ran in.
async fn order(weights: &[usize]) -> Vec<usize> {
    let queue = queue(1);
    let held = hold(queue);
    let (ran, order): (Sender<usize>, Receiver<usize>) = channel();
    let mut calls = Vec::new();
    for (index, weight) in weights.iter().enumerate() {
        let ran = ran.clone();
        let mut call = Box::pin(queue.run(*weight, move |_| ran.send(index).unwrap()));
        assert!(poll!(&mut call).is_pending());
        calls.push(call);
    }
    drop((held, ran));
    for call in calls {
        assert_eq!(answer(call).await, Some(()));
    }
    order.iter().collect()
}

#[tokio::test]
async fn work_of_one_weight_runs_in_arrival_order() {
    assert_eq!(order(&[7; 12]).await, (0..12).collect::<Vec<_>>());
}

#[tokio::test]
async fn the_lightest_goes_first_and_every_fourth_is_the_oldest() {
    // The held place was the first take. Three of the lightest follow, the
    // oldest first among equals, then the oldest of all, and so on.
    assert_eq!(
        order(&[9, 8, 1, 5, 1, 2, 3, 4, 6, 7]).await,
        [2, 4, 5, 0, 6, 7, 3, 1, 8, 9]
    );
}

#[tokio::test]
async fn heavy_work_is_reached_however_much_lighter_work_arrives() {
    let queue = queue(1);
    let held = hold(queue);
    // Every light work submits the next one before it ends.
    fn light(queue: &'static WorkQueue, runs: Arc<AtomicUsize>) {
        if runs.fetch_add(1, Ordering::SeqCst) < 1_000 {
            queue.submit(0, Box::new(move || light(queue, runs)));
        }
    }
    let runs = Arc::new(AtomicUsize::new(0));
    light(queue, runs.clone());
    let mut heavy = pin!(queue.run(usize::MAX, move |_| runs.load(Ordering::SeqCst)));
    assert!(poll!(&mut heavy).is_pending());
    drop(held);
    // One light work was before it.
    assert!(answer(heavy).await.is_some_and(|runs| runs <= 8));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn at_most_as_much_runs_as_there_are_places_and_all_of_it_finishes() {
    let queue = queue(3);
    let running = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let calls = (0..24).map(|index| {
        let (running, most) = (running.clone(), most.clone());
        tokio::spawn(queue.run(0, move |_| {
            most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            running.fetch_sub(1, Ordering::SeqCst);
            index
        }))
    });
    for (index, call) in calls.collect::<Vec<_>>().into_iter().enumerate() {
        assert_eq!(call.await.unwrap(), Some(index));
    }
    assert_eq!(most.load(Ordering::SeqCst), 3);
    idle(queue).await;
}

#[tokio::test]
async fn work_that_panics_gives_nothing_and_frees_its_place() {
    let queue = queue(1);
    let failed = queue.run(0, |_| -> u8 { panic!("fixture") });
    assert_eq!(answer(failed).await, None);
    let next = queue.run(0, |waits| {
        (waits(), std::thread::current().name().map(str::to_string))
    });
    let name = Some("work-queue-test".to_string());
    assert_eq!(answer(next).await, Some((true, name)));
    idle(queue).await;
}

#[tokio::test]
async fn a_caller_dropped_while_it_waits_leaves_with_its_work() {
    let queue = queue(1);
    let held = hold(queue);
    let data = Arc::new(());
    let mut stays = pin!(queue.run(0, |_| 1));
    assert!(poll!(&mut stays).is_pending());
    {
        let data = data.clone();
        let mut leaves = pin!(queue.run(0, move |_| drop(data)));
        assert!(poll!(&mut leaves).is_pending());
        assert_eq!(queue.lock().waiting.len(), 2);
    }
    // Its text is freed at once, not when its turn would have come.
    assert_eq!(Arc::strong_count(&data), 1);
    assert_eq!(queue.lock().waiting.len(), 1);
    drop(held);
    assert_eq!(answer(stays).await, Some(1));
}

#[tokio::test]
async fn work_whose_caller_left_keeps_its_place_until_it_ends() {
    let queue = queue(1);
    let (go_on, may_go_on) = channel::<()>();
    let (tell, told) = channel();
    {
        let mut call = pin!(queue.run(0, move |waits| {
            tell.send(waits()).unwrap();
            may_go_on.recv().unwrap();
            tell.send(waits()).unwrap();
        }));
        assert!(poll!(&mut call).is_pending());
        assert_eq!(told.recv_timeout(LONG), Ok(true));
    }
    let mut next = pin!(queue.run(0, |_| 1));
    assert!(poll!(&mut next).is_pending());
    assert_eq!(queue.lock().waiting.len(), 1);
    go_on.send(()).unwrap();
    assert_eq!(told.recv_timeout(LONG), Ok(false));
    assert_eq!(answer(next).await, Some(1));
}

#[test]
fn a_thread_that_cannot_start_leaves_the_work_to_another_or_does_it() {
    let ran = Arc::new(AtomicUsize::new(0));
    let queue = queue(2);
    for id in 0..2 {
        let ran = ran.clone();
        let work: Work = Box::new(move || {
            ran.fetch_add(1, Ordering::SeqCst);
        });
        queue.lock().waiting.push_back(Waiting {
            id,
            weight: 0,
            work,
        });
    }
    queue.lock().threads = 2;
    queue.without_a_thread();
    assert_eq!((ran.load(Ordering::SeqCst), queue.lock().threads), (0, 1));
    queue.without_a_thread();
    assert_eq!((ran.load(Ordering::SeqCst), queue.lock().threads), (2, 0));
}

/// Neither the callers nor the queue need a worker of the runtime.
#[test]
fn callers_that_block_every_thread_of_the_runtime_get_their_answer() {
    let queue = queue(1);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .max_blocking_threads(2)
        .build()
        .unwrap();
    let (done, answers) = channel();
    let all = Arc::new(std::sync::Barrier::new(3));
    for index in 0..3 {
        let (handle, done, all) = (runtime.handle().clone(), done.clone(), all.clone());
        let block = move || {
            all.wait();
            let _ = done.send(tokio::task::block_in_place(|| {
                handle.block_on(queue.run(0, move |_| index))
            }));
        };
        if index == 0 {
            runtime.spawn(async move { block() });
        } else {
            runtime.spawn_blocking(block);
        }
    }
    let mut seen = [0; 3].map(|_: u8| answers.recv_timeout(LONG).unwrap());
    seen.sort_unstable();
    assert_eq!(seen, [Some(0), Some(1), Some(2)]);
}

#[test]
fn a_queue_has_at_least_one_place() {
    assert_eq!(WorkQueue::new("none", 0).places, 1);
    assert_eq!(WorkQueue::new("three", 3).places, 3);
}
