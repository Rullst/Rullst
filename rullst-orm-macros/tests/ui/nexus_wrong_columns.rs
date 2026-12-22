use rullst_orm_macros::Nexus;

#[derive(Nexus)]
#[nexus(primary_key = "uuid")]
struct Account {
    id: i32,
}

#[derive(Nexus)]
struct Setting {
    code: String,
}

#[derive(Nexus)]
#[nexus(tenant = "team_id")]
struct Invoice {
    id: i32,
}

#[derive(Nexus)]
#[nexus(tenant = "team_id")]
struct Order {
    id: i32,
    team_id: i64,
}

fn main() {}
