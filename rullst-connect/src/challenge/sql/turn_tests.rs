//! Which turn a save takes, without a database server.

use super::*;
use std::sync::Mutex;

fn limit(max_entries: u32, replaces_oldest: bool) -> EntryLimit {
    EntryLimit {
        max_entries,
        replaces_oldest,
        near: Arc::default(),
    }
}

/// The turns one save takes when it counts `entries` and 16 can run at once.
async fn turns(limit: &EntryLimit, entries: u64) -> Vec<Turn> {
    let taken = Mutex::new(Vec::new());
    let save = |turn| {
        taken.lock().unwrap().push(turn);
        let admitted = limit.admits(turn, entries, 16);
        async move { Ok(admitted) }
    };
    limit.take_turns(save).await.unwrap();
    taken.into_inner().unwrap()
}

#[tokio::test]
async fn a_refusing_store_never_waits() {
    let limit = limit(20, false);
    for entries in [0, 4, 5, 20, 40] {
        assert_eq!(turns(&limit, entries).await, [Turn::Free]);
    }
}

#[tokio::test]
async fn saves_share_a_turn_while_there_is_room_for_all_of_them() {
    let limit = limit(20, true);
    // Sixteen saves that each counted four end at twenty.
    assert_eq!(turns(&limit, 4).await, [Turn::Shared]);
    assert_eq!(turns(&limit, 5).await, [Turn::Shared, Turn::Alone]);
    // The next save, through a clone too, does not try the shared turn again,
    assert_eq!(turns(&limit.clone(), 20).await, [Turn::Alone]);
    assert_eq!(turns(&limit, 4).await, [Turn::Alone]);
    // and the one after it knows there is room.
    assert_eq!(turns(&limit, 4).await, [Turn::Shared]);
}

#[tokio::test]
async fn a_failed_save_takes_no_other_turn() {
    let limit = limit(20, true);
    let count = Mutex::new(0);
    let result = limit
        .take_turns(|_| {
            *count.lock().unwrap() += 1;
            async { Err(unavailable("test")) }
        })
        .await;
    assert_eq!(result, Err(unavailable("test")));
    assert_eq!(count.into_inner().unwrap(), 1);
}
