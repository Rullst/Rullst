extern crate rullst_core as rullst;

use rullst::html;

struct User {
    name: String,
}

fn main() {
    let user = User {
        name: String::from("Ada"),
    };
    let _ = html! { <p>{user}</p> };
    let _ = html! { <p>{user.name}</p> };
}
