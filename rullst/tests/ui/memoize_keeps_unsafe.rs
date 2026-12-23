use rullst::memoize;

/// # Safety
/// `count` is not zero.
#[memoize]
unsafe fn divided(count: u32) -> u32 {
    10 / count
}

fn main() {
    let _ = divided(1);
}
