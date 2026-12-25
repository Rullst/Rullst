//! Every column helper with every combination of modifiers creates a table,
//! and is added to one, on every driver.

use rullst_orm::schema::{Blueprint, Column, ColumnDefault, Schema};
use rullst_orm::{Error, Orm};

#[derive(rullst_orm::Enum, Debug, Clone, Copy, PartialEq, Eq)]
#[rullst_enum(type_name = "contract_modifier_state", rename_all = "snake_case")]
enum State {
    Draft,
    Sent,
}

/// A helper, a default of its type, and whether MySQL/MariaDB can index it.
fn helpers(driver: &str) -> Vec<(&'static str, ColumnDefault, bool)> {
    let text = || ColumnDefault::Text("draft".to_string());
    let mut helpers = vec![
        ("string", text(), false),
        ("integer", ColumnDefault::Integer(1), true),
        ("big_integer", ColumnDefault::Integer(1), true),
        ("float", ColumnDefault::Float(1.5), true),
        ("boolean", ColumnDefault::Integer(1), true),
        ("enum_col", text(), false),
    ];
    // PostgreSQL enum types need `strict-postgres`.
    if driver != "postgres" || cfg!(feature = "strict-postgres") {
        helpers.push(("native_enum", text(), true));
    }
    // The SQLx `Any` pool refuses date/time columns on the servers.
    if driver == "sqlite" || cfg!(any(feature = "strict-postgres", feature = "strict-mysql")) {
        for helper in ["date", "time", "timestamp", "timestamp_tz"] {
            helpers.push((helper, ColumnDefault::CurrentTimestamp, true));
        }
    }
    helpers
}

fn add<'a>(table: &'a mut Blueprint, helper: &str) -> &'a mut Column {
    match helper {
        "string" => table.string("value"),
        "integer" => table.integer("value"),
        "big_integer" => table.big_integer("value"),
        "float" => table.float("value"),
        "boolean" => table.boolean("value"),
        "enum_col" => table.enum_col("value", vec!["draft", "it's"]),
        "native_enum" => table.native_enum::<State>("value"),
        "date" => table.date("value"),
        "time" => table.time("value"),
        "timestamp" => table.timestamp("value"),
        "timestamp_tz" => table.timestamp_tz("value"),
        other => panic!("unknown helper {other}"),
    }
}

pub async fn exercise() {
    let driver = Orm::driver().expect("initialized driver");
    // A new name each time: a pooled SQLite connection checks a new column
    // against the table it last saw under that name.
    let mut number = 0;
    for (helper, value, indexable) in helpers(driver) {
        for not_null in [false, true] {
            for default in [None, Some(ColumnDefault::Null), Some(value.clone())] {
                if not_null && default == Some(ColumnDefault::Null) {
                    continue; // Contradictory: MySQL refuses it.
                }
                for unique in [false, true] {
                    if unique && driver == "mysql" && !indexable {
                        continue; // Refused before any DDL runs.
                    }
                    number += 1;
                    let case = format!(
                        "{driver} {helper} not_null={not_null} default={default:?} unique={unique}"
                    );
                    let modify = |column: &mut Column| {
                        if not_null {
                            column.not_null();
                        }
                        if let Some(default) = &default {
                            column.default(default.clone());
                        }
                        if unique {
                            column.unique();
                        }
                    };
                    created(&format!("contract_created_{number}"), &case, |table| {
                        modify(add(table, helper))
                    })
                    .await;
                    // SQLite cannot add these to a table that exists.
                    let refused = driver == "sqlite"
                        && (not_null && default.is_none()
                            || default == Some(ColumnDefault::CurrentTimestamp));
                    if !refused {
                        added(&format!("contract_added_{number}"), &case, |table| {
                            modify(add(table, helper))
                        })
                        .await;
                    }
                }
            }
        }
    }
    enum_check_applies(driver).await;
}

async fn created(name: &str, case: &str, column: impl FnOnce(&mut Blueprint)) {
    Schema::create(name, |table| {
        table.id();
        column(table);
    })
    .await
    .unwrap_or_else(|error| panic!("create {case}: {error}"));
    drop_table(name).await;
}

async fn added(name: &str, case: &str, column: impl FnOnce(&mut Blueprint)) {
    Schema::create(name, |table| {
        table.id();
    })
    .await
    .expect("create table");
    Schema::table(name, column)
        .await
        .unwrap_or_else(|error| panic!("add {case}: {error}"));
    drop_table(name).await;
}

async fn drop_table(name: &str) {
    Schema::drop_if_exists(name).await.expect("drop table");
}

/// The constraint still holds, with the default and NOT NULL beside it.
async fn enum_check_applies(driver: &str) {
    Schema::create("contract_modifiers", |table| {
        table.id();
        table.integer("n").not_null();
        table
            .enum_col("value", vec!["draft", "it's"])
            .not_null()
            .default(ColumnDefault::Text("draft".to_string()));
    })
    .await
    .expect("create enum table");
    let insert = |sql: &'static str| async move { Orm::raw(sql).execute().await };
    for accepted in [
        "INSERT INTO contract_modifiers (n) VALUES (1)",
        "INSERT INTO contract_modifiers (n, value) VALUES (2, 'it''s')",
    ] {
        insert(accepted).await.expect(accepted);
    }
    for refused in [
        "INSERT INTO contract_modifiers (n, value) VALUES (3, 'other')",
        "INSERT INTO contract_modifiers (n, value) VALUES (4, NULL)",
    ] {
        let result: Result<_, Error> = insert(refused).await;
        assert!(result.is_err(), "{driver}: {refused}");
    }
    let rows: Vec<(String,)> = Orm::raw("SELECT value FROM contract_modifiers ORDER BY n")
        .map_to()
        .await
        .expect("stored values");
    assert_eq!(
        rows,
        [("draft".to_string(),), ("it's".to_string(),)],
        "{driver}"
    );
    drop_table("contract_modifiers").await;
}
