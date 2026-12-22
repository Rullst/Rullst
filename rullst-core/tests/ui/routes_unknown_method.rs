extern crate rullst_core as rullst;

use rullst::routes;

async fn page() -> &'static str {
    "page"
}

fn main() {
    let _ = routes![
        get("/" => page),
        options("/upload" => page),
    ];
}
