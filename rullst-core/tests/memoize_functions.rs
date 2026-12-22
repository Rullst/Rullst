//! `#[memoize]` on the shapes of functions it keeps: attributes, generics,
//! destructured parameters and `async`, against the real cache.

extern crate rullst_core as rullst;

use rullst::memoize;
use serde::Serialize;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The name of `T` for `value`.
#[memoize]
fn typed<T>(value: T) -> String
where
    T: Serialize,
{
    let _ = &value;
    std::any::type_name::<T>().to_string()
}

#[memoize]
fn anonymous(value: impl Serialize + Copy) -> usize {
    let _ = value;
    std::mem::size_of_val(&value)
}

#[memoize]
fn repeated<const N: usize>(text: &str) -> String {
    text.repeat(N)
}

struct Table<T>(std::marker::PhantomData<T>);

impl<T> Table<T> {
    // Neither the arguments nor the signature name `T`.
    #[memoize]
    fn name(prefix: &str) -> String {
        format!("{prefix}{}", std::any::type_name::<T>())
    }
}

trait Kind {
    const NAME: &'static str;

    #[memoize]
    fn label(count: u32) -> String {
        format!("{count} {}", Self::NAME)
    }
}

struct Cat;
struct Dog;

impl Kind for Cat {
    const NAME: &'static str = "cats";
}

impl Kind for Dog {
    const NAME: &'static str = "dogs";
}

#[test]
fn instances_with_equal_arguments_never_share_a_result() {
    for _ in 0..2 {
        assert_eq!(typed(1_u8), "u8");
        assert_eq!(typed(1_i64), "i64");
        assert_eq!(anonymous(1_u8), 1);
        assert_eq!(anonymous(1_i64), 8);
        assert_eq!(repeated::<2>("ab"), "abab");
        assert_eq!(repeated::<3>("ab"), "ababab");
        assert_eq!(Table::<u8>::name("t:"), "t:u8");
        assert_eq!(Table::<&str>::name("t:"), "t:&str");
        assert_eq!(Cat::label(2), "2 cats");
        assert_eq!(Dog::label(2), "2 dogs");
    }
}

static ADDED: AtomicUsize = AtomicUsize::new(0);

#[memoize]
fn added((left, right): (i32, i32), mut result: i32, cache_key: &str) -> String {
    ADDED.fetch_add(1, Ordering::SeqCst);
    result += left + right;
    format!("{cache_key}{result}")
}

#[test]
fn destructured_and_mutable_parameters_are_part_of_the_key() {
    assert_eq!(added((1, 2), 3, "="), "=6");
    assert_eq!(added((1, 2), 3, "="), "=6");
    assert_eq!(ADDED.load(Ordering::SeqCst), 1);
    assert_eq!(added((2, 1), 3, "="), "=6");
    assert_eq!(added((1, 2), 4, "="), "=7");
    assert_eq!(ADDED.load(Ordering::SeqCst), 3);
}

static LOADS: AtomicUsize = AtomicUsize::new(0);

#[memoize]
async fn loaded(id: u32, gate: &str) -> Result<String, String> {
    tokio::task::yield_now().await;
    let count = LOADS.fetch_add(1, Ordering::SeqCst);
    if gate == "closed" {
        Err("closed".to_string())?;
    }
    Ok(format!("{id}/{count}"))
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

#[tokio::test]
async fn an_async_function_is_cached_and_its_future_is_send() {
    let first = assert_send(loaded(1, "open")).await.unwrap();
    assert_eq!(loaded(1, "open").await.unwrap(), first);
    assert_eq!(LOADS.load(Ordering::SeqCst), 1);
    assert_ne!(loaded(2, "open").await.unwrap(), first);
    // An error that `?` returns is not stored.
    assert_eq!(loaded(1, "closed").await, Err("closed".to_string()));
    assert_eq!(loaded(1, "closed").await, Err("closed".to_string()));
    assert_eq!(LOADS.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_call_that_is_dropped_while_it_awaits_leaves_nothing_behind() {
    #[memoize]
    async fn slow(id: u32) -> u32 {
        tokio::time::sleep(std::time::Duration::from_millis(id.into())).await;
        id
    }
    let brief = std::time::Duration::from_millis(1);
    assert!(tokio::time::timeout(brief, slow(60_000)).await.is_err());
    // The cache still works for other calls: no lock was left held.
    assert_eq!(slow(1).await, 1);
    assert_eq!(slow(1).await, 1);
}
