#![deny(deprecated)]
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
extern "C" fn exported(count: u32) -> u32 {
    count
}

#[memoize]
fn unused<T>(count: u32) -> u32 {
    count
}

#[memoize]
fn unnamed(count: u32, _: u32) -> u32 {
    count
}

fn main() {
    // Every one is called as before 13.1.0-rc.2.
    let _ =
        Prices::total(1) + seconds(1) + ready(1) + fixed(1) + exported(1) + unused(1) + unnamed(1);
}
