//! How often a transaction runs. The live MySQL and MariaDB tests of
//! `tests/quota_sql_live_support/contention.rs` run the SQL.

use super::*;

const DEADLOCK: u16 = 1213;
const CHANGED_ROW: u16 = 1020;
const LOCK_WAIT_TIMEOUT: u16 = 1205;

/// Fails every attempt with the server error that `number` gives for the
/// statement it began with. Returns those statements and the last error.
async fn attempts(
    number: fn(Option<&'static str>) -> Option<u16>,
) -> (Vec<Option<&'static str>>, usize) {
    let mut begun = Vec::new();
    let error = repeat_conflicts(|begin_statement| {
        begun.push(begin_statement);
        assert!(begun.len() < 100, "unbounded");
        let run = begun.len();
        async move { Err::<(), _>(Failure::classify(number(begin_statement), run)) }
    })
    .await
    .unwrap_err();
    (begun, error)
}

#[tokio::test]
async fn conflicts_are_repeated_and_not_without_end() {
    for number in [|_| Some(DEADLOCK), |_| Some(CHANGED_ROW)] {
        let (begun, last) = attempts(number).await;
        let mut expected = vec![Some(BEGIN_AGAIN); 10];
        expected[0] = None;
        assert_eq!(begun, expected);
        assert_eq!(last, 10);
    }
}

#[tokio::test]
async fn other_errors_are_not_repeated() {
    // The last one: the server's own isolation level is the refused one.
    for number in [|_| None, |_| Some(LOCK_WAIT_TIMEOUT), |_| Some(1665)] {
        assert_eq!(attempts(number).await, (vec![None], 1));
    }
}

#[tokio::test]
async fn a_server_that_refuses_the_isolation_level_gets_its_own_again() {
    let (begun, last) = attempts(|begin_statement| {
        Some(if begin_statement.is_some() {
            1665
        } else {
            DEADLOCK
        })
    })
    .await;
    let mut expected = vec![None; 10];
    expected[1] = Some(BEGIN_AGAIN);
    assert_eq!(begun, expected);
    assert_eq!(last, 10);
}

#[tokio::test]
async fn a_refused_isolation_level_does_not_extend_the_bound() {
    let mut runs = 0;
    let error = repeat_conflicts(|_| {
        runs += 1;
        assert!(runs < 100, "unbounded");
        let number = if runs == 10 { 1665 } else { DEADLOCK };
        let run = runs;
        async move { Err::<(), _>(Failure::classify(Some(number), run)) }
    })
    .await;
    assert_eq!((error, runs), (Err(10), 10));
}

#[tokio::test]
async fn a_success_after_a_conflict_is_the_result() {
    let mut runs = 0;
    let result = repeat_conflicts(|_| {
        runs += 1;
        let run = runs;
        async move {
            if run < 3 {
                Err(Failure::Conflict("conflict"))
            } else {
                Ok(run)
            }
        }
    })
    .await;
    assert_eq!((result, runs), (Ok(3), 3));
}

#[test]
fn the_server_number_starts_the_text() {
    assert_eq!(
        server_number("1213 (40001): Deadlock found when trying to get lock"),
        Some(1213)
    );
    assert_eq!(
        server_number("1020 (HY000): Record has changed since last read"),
        Some(1020)
    );
    assert_eq!(server_number("1213: no SQLSTATE"), Some(1213));
    assert_eq!(server_number("deadlock 1213"), None);
    assert_eq!(server_number("1213"), None);
    assert_eq!(server_number("99999 (HY000): out of range"), None);
}

/// Only a database error of MySQL/MariaDB is read: another driver's text can
/// start with a number too.
#[tokio::test]
async fn only_mysql_errors_are_conflicts() {
    sqlx::any::install_default_drivers();
    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    let syntax = || async { sqlx::query("NOT SQL").execute(&pool).await.unwrap_err() };
    assert!(matches!(
        Failure::during(true, ())(syntax().await),
        Failure::Other(())
    ));
    assert!(matches!(
        Failure::during(false, ())(syntax().await),
        Failure::Other(())
    ));
    assert!(matches!(
        Failure::during(true, ())(sqlx::Error::PoolClosed),
        Failure::Other(())
    ));
}

#[tokio::test]
async fn a_failed_attempt_is_rolled_back_and_a_success_committed() {
    sqlx::any::install_default_drivers();
    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE t (n INTEGER)")
        .execute(&pool)
        .await
        .unwrap();
    for (result, rows) in [(Err(Failure::Conflict("conflict")), 0), (Ok(()), 1)] {
        let mut transaction = pool.begin().await.unwrap();
        sqlx::query("INSERT INTO t (n) VALUES (1)")
            .execute(&mut *transaction)
            .await
            .unwrap();
        let succeeds = result.is_ok();
        let finished = finish(transaction, result, "unavailable").await;
        assert_eq!(finished.is_ok(), succeeds);
        assert!(succeeds || matches!(finished, Err(Failure::Conflict("conflict"))));
        let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM t")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(stored, rows);
    }
}
