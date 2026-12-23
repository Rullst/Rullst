//! Functions that compiled under `#[memoize]` before 13.1.0-rc.2 because it
//! left a part of them out. They are compiled and called the same way, and
//! without a warning. One of them awaits, which its text must not hide.
#![deny(warnings)]

extern crate rullst_core as rullst;

use rullst::memoize;

struct Prices;

impl Prices {
    #[memoize]
    fn total(&self, count: u32) -> u32 {
        count
    }
}

#[memoize(ttl = 60)]
fn seconds(count: u32) -> u32 {
    count
}

#[memoize]
async fn ready(count: u32) -> u32 {
    count
}

#[memoize]
const fn fixed(count: u32) -> u32 {
    count
}

#[memoize]
#[unsafe(no_mangle)]
extern "C" fn rullst_test_exported(count: u32) -> u32 {
    count
}

#[memoize]
fn unused<T>(count: u32) -> u32 {
    fn same<T>(value: T) -> T {
        value
    }
    same(count)
}

#[memoize]
fn unnamed(count: u32, _: u32) -> u32 {
    count
}

#[cfg(target_arch = "x86_64")]
#[memoize]
#[target_feature(enable = "sse2")]
fn wide(count: u32) -> u32 {
    count
}

#[cfg(not(target_arch = "x86_64"))]
#[memoize]
fn wide(count: u32) -> u32 {
    count
}

/// The application's own macro, which has the name of one that awaits.
macro_rules! join {
    ($left:expr, $right:expr) => {
        $left + $right
    };
}

#[memoize]
async fn joined(count: u32) -> u32 {
    join!(count, 0)
}

macro_rules! ignored {
    ($($token:tt)*) => {
        0
    };
}

impl Prices {
    #[memoize]
    fn named(&self, count: u32) -> u32 {
        count + ignored!(self.rate)
    }
}

struct Pair {
    left: u32,
}

#[memoize]
async fn deferred(count: u32) -> u32 {
    let later = async |Pair { left }: Pair| std::future::ready(left).await;
    drop(later(Pair { left: 1 }));
    count
}

#[memoize]
async fn converted(count: u32) -> u32 {
    fn first<A, B>(pair: (A, B)) -> A {
        pair.0
    }
    let later = async |count| first::<u32, u32>(std::future::ready((count, 0)).await);
    drop(later(count));
    count
}

#[memoize]
fn constant<const LIMIT: u32>(count: u32) -> u32 {
    const LIMIT: u32 = 0;
    LIMIT + count
}

/// Runs what a function without `async` builds.
fn block<T>(future: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    runtime.unwrap().block_on(future)
}

#[memoize]
async fn blocking_page(count: u32) -> rullst::html::Markup {
    rullst::html! { <p>{block(async move { std::future::ready(count).await })}</p> }
}

#[memoize]
async fn closure_page(count: u32) -> rullst::html::Markup {
    fn run<F: Future<Output = u32>>(load: impl FnOnce(u32) -> F, count: u32) -> u32 {
        block(load(count))
    }
    rullst::html! { <p>{run(async |count| std::future::ready(count).await, count)}</p> }
}

#[memoize]
async fn queue_page(count: u32) -> rullst::html::Markup {
    rullst::html! { <p>Queue (async jobs: {std::future::ready(count).await})</p> }
}

impl Prices {
    #[memoize]
    fn formatted(&self, count: u32) -> String {
        format!("{}", {
            struct Local(u32);
            impl Local {
                fn get(&self) -> u32 {
                    self.0
                }
            }
            Local(count).get()
        })
    }
}

#[memoize]
fn listed<T>(count: u32) -> Vec<u32> {
    vec![{
        fn same<T>(value: T) -> T {
            value
        }
        same(count)
    }]
}

#[test]
fn a_function_is_called_without_the_parts_it_does_not_use() {
    let _prices = Prices;
    for _ in 0..2 {
        assert_eq!(Prices::total(1), 1);
        assert_eq!(Prices::named(1), 1);
        assert_eq!(seconds(1), 1);
        assert_eq!(ready(1), 1);
        assert_eq!(fixed(1), 1);
        assert_eq!(rullst_test_exported(1), 1);
        assert_eq!(unused(1), 1);
        assert_eq!(unnamed(1), 1);
        assert_eq!(wide(1), 1);
        assert_eq!(joined(1), 1);
        assert_eq!(deferred(1), 1);
        assert_eq!(converted(1), 1);
        assert_eq!(constant(1), 1);
        assert_eq!(blocking_page(1), "<p>1</p>");
        assert_eq!(closure_page(1), "<p>1</p>");
        assert_eq!(block(queue_page(1)), "<p>Queue (async jobs: 1)</p>");
        assert_eq!(Prices::formatted(1), "1");
        assert_eq!(listed(1), [1]);
    }
}
