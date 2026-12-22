use rullst_orm_macros::Nexus;

#[derive(Nexus)]
#[nexus(lbael = "Accounts")]
struct Account {
    id: i32,
}

#[derive(Nexus)]
struct Profile {
    id: i32,
    #[nexus(searchable)]
    name: String,
}

#[derive(Nexus)]
struct Contact {
    id: i32,
    #[nexus(kind = "emali")]
    address: String,
}

fn main() {}
