use rullst::html;
use rullst::html::Markup;

// A type parameter, not a type of the case: for a type the compiler lists
// other implementers of the trait, in an order that the features change.
fn row<T>(value: T) -> Markup {
    html! { <p>{value}</p> }
}

fn main() {
    let _ = row("Ada");
}
