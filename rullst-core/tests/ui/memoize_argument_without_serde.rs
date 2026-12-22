extern crate rullst_core as rullst;

use rullst::memoize;

struct Period {
    year: u32,
}

#[memoize]
fn total(period: Period) -> u32 {
    period.year
}

fn main() {
    let _ = total(Period { year: 2026 });
}
