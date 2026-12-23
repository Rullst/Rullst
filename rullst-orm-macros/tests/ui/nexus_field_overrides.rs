use rullst_orm_macros::Nexus;

#[derive(Nexus)]
struct Secret {
    id: i32,
    #[orm(encrypted)]
    #[nexus(kind = "text")]
    token: String,
}

#[derive(Nexus)]
struct Ticket {
    id: i32,
    #[nexus(kind = "enum")]
    status: String,
}

#[derive(Nexus)]
struct Note {
    id: i32,
    #[nexus(kind = "text", options = "a,b")]
    body: String,
}

#[derive(Nexus)]
struct Tuple(i32);

#[derive(Nexus)]
enum State {
    Open,
}

fn main() {}
