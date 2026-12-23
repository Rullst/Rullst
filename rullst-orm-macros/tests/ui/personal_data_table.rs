use rullst_orm_macros::PersonalData;

#[derive(PersonalData)]
#[orm(table = 5)]
struct Account {
    id: i32,
    #[privacy]
    email: String,
}

fn main() {}
