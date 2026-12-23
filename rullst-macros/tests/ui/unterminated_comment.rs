use rullst_macros::html;

fn main() {
    let _ = html! {
        <main>
            <p>"first"</p>
            <!-- the end is missing
            <p>"second"</p>
        </main>
    };
}
