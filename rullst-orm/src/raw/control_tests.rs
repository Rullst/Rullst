use super::{decide, ends_transaction};

const DRIVERS: [&str; 3] = ["sqlite", "postgres", "mysql"];

#[test]
fn statements_that_end_the_transaction_are_named() {
    for (sql, statement) in [
        ("COMMIT", "COMMIT"),
        (" commit work;", "COMMIT"),
        (";COMMIT", "COMMIT"),
        (" ; ; COMMIT", "COMMIT"),
        ("COMMIT AND CHAIN", "COMMIT"),
        ("ROLLBACK", "ROLLBACK"),
        ("rollback;", "ROLLBACK"),
        ("ROLLBACK WORK", "ROLLBACK"),
        ("ROLLBACK TRANSACTION", "ROLLBACK"),
        ("ROLLBACK AND CHAIN", "ROLLBACK"),
        ("END", "END"),
        ("abort;", "ABORT"),
        ("-- done\n/* now */ COMMIT", "COMMIT"),
        ("/**/COMMIT", "COMMIT"),
    ] {
        for driver in DRIVERS {
            assert_eq!(ends_transaction(sql, driver), Some(statement), "{sql}");
        }
    }
}

#[test]
fn other_statements_are_left_alone() {
    for sql in [
        "",
        ";",
        "-- COMMIT",
        "/* COMMIT",
        "ROLLBACK TO mine",
        "ROLLBACK /* to */ TO mine",
        "ROLLBACK WORK TO SAVEPOINT mine",
        "rollback transaction to savepoint mine",
        "SAVEPOINT mine",
        "RELEASE SAVEPOINT mine",
        "SELECT 1 -- ; COMMIT",
        "SELECT 1 /* ; COMMIT; */",
        "SELECT 4/2-1; SELECT 2",
        "UPDATE jobs SET state = 'COMMIT'",
        "UPDATE jobs SET state = 'it''s; COMMIT'",
        "SELECT \"; COMMIT\", `; COMMIT`, [; COMMIT]",
        "COMMITTED",
        "START REPLICA",
        "START",
        "PREPARE plan AS SELECT 1",
        "EXPLAIN SELECT 1",
        "CREATE TRIGGER t AFTER INSERT ON a BEGIN UPDATE a SET n = CASE WHEN 1 THEN 2 END; END;",
        "CREATE TEMP TRIGGER t AFTER INSERT ON a BEGIN SELECT 1; SELECT 2; END",
    ] {
        for driver in DRIVERS {
            assert_eq!(ends_transaction(sql, driver), None, "{driver}: {sql}");
        }
    }
}

#[test]
fn each_database_reads_the_text_its_own_way() {
    for (sql, driver, statement) in [
        ("BEGIN", "mysql", "BEGIN"),
        ("begin work", "mysql", "BEGIN"),
        ("start transaction read only", "mysql", "START TRANSACTION"),
        ("# note\nCOMMIT", "mysql", "COMMIT"),
        ("/*! COMMIT */", "mysql", "COMMIT"),
        ("/*!50000 COMMIT */", "mysql", "COMMIT"),
        ("/*M!100100 COMMIT */", "mysql", "COMMIT"),
        ("/* a /* b */ c */ COMMIT", "postgres", "COMMIT"),
        ("/* /* */ /* */ */ COMMIT", "postgres", "COMMIT"),
        ("PREPARE TRANSACTION 'x'", "postgres", "PREPARE TRANSACTION"),
        ("SELECT 1; COMMIT", "sqlite", "COMMIT"),
        ("SELECT ';'; -- ;\n /* ; */ END", "sqlite", "END"),
        (
            "SELECT [a;b], \"c;\", 4/2-1; ROLLBACK",
            "sqlite",
            "ROLLBACK",
        ),
        (
            "CREATE TRIGGER t AFTER INSERT ON a BEGIN SELECT 1; END; COMMIT",
            "sqlite",
            "COMMIT",
        ),
        (
            "CREATE TEMPORARY TRIGGER t AFTER INSERT ON a BEGIN SELECT 1; END; COMMIT",
            "sqlite",
            "COMMIT",
        ),
        ("CREATE TABLE a (n INT); COMMIT", "sqlite", "COMMIT"),
    ] {
        for other in DRIVERS {
            let expected = (other == driver).then_some(statement);
            assert_eq!(ends_transaction(sql, other), expected, "{other}: {sql}");
        }
    }
    let compound = "BEGIN NOT ATOMIC SELECT 1; END";
    assert_eq!(ends_transaction(compound, "mysql"), None);
}

#[test]
fn a_statement_is_refused_only_when_the_application_opted_in() {
    assert_eq!(decide(None, true).ok(), Some(None));
    assert_eq!(decide(Some("COMMIT"), false).ok(), Some(Some("COMMIT")));
    assert!(matches!(
        decide(Some("COMMIT"), true),
        Err(crate::Error::Validation(message)) if message.contains("a raw COMMIT")
    ));
}
