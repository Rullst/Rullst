use rullst::memoize;

struct Prices {
    rate: u32,
}

impl Prices {
    #[memoize]
    fn total(&self, count: u32) -> u32 {
        self.rate * count
    }
}

fn main() {
    let _ = Prices { rate: 2 }.total(3);
}
