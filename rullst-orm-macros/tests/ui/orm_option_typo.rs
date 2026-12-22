use rullst_orm_macros::Orm;

#[derive(Orm)]
#[orm(table = "accounts", soft_delte, full_row_save)]
struct Account {
    id: i32,
}

#[derive(Orm)]
#[orm(table = "profiles", full_row_save)]
struct Profile {
    id: i32,
    #[orm(db_defualt)]
    created_by: String,
}

fn main() {}
