#![deny(unused_must_use, deprecated)]

use rullst::memoize;

#[memoize]
#[must_use = "the total is not stored anywhere else"]
fn total(count: u32) -> u32 {
    count
}

fn main() {
    total(1);
}
