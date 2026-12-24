//! How often a MySQL transaction runs; `challenge_sql_servers` runs the SQL.

use super::*;

const DEADLOCK: u16 = 1213;
const CHANGED_ROW: u16 = 1020;
const LOCK_WAIT_TIMEOUT: u16 = 1205;

/// Fails every attempt with the server error that `number` gives for the
/// statement it began with. Returns those statements and the last error.
async fn attempts(
    number: fn(Option<&'static str>) -> Option<u16>,
) -> (Vec<Option<&'static str>>, ChallengeError) {
    let mut begun = Vec::new();
    let error = repeat_conflicts(|begin_statement| {
        begun.push(begin_statement);
        assert!(begun.len() < 100, "unbounded");
        let error = ChallengeError::Invalid(if begun.len() == 10 {
            "tenth"
        } else {
            "earlier"
        });
        async move { Err::<(), _>(Failure::classify(number(begin_statement), error)) }
    })
    .await
    .unwrap_err();
    (begun, error)
}

#[tokio::test]
async fn conflicts_are_repeated_and_not_without_end() {
    for number in [|_| Some(DEADLOCK), |_| Some(CHANGED_ROW)] {
        let (begun, error) = attempts(number).await;
        let mut expected = vec![Some(BEGIN_AGAIN); 10];
        expected[0] = None;
        assert_eq!(begun, expected);
        assert_eq!(error, ChallengeError::Invalid("tenth"));
    }
}

#[tokio::test]
async fn other_errors_are_not_repeated() {
    // The last one: the server's own isolation level is the refused one.
    for number in [|_| None, |_| Some(LOCK_WAIT_TIMEOUT), |_| Some(1665)] {
        let (begun, error) = attempts(number).await;
        assert_eq!(begun, [None]);
        assert_eq!(error, ChallengeError::Invalid("earlier"));
    }
}

#[tokio::test]
async fn a_server_that_refuses_the_isolation_level_gets_its_own_again() {
    let (begun, error) = attempts(|begin_statement| {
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
    assert_eq!(error, ChallengeError::Invalid("tenth"));
}

#[tokio::test]
async fn a_refused_isolation_level_does_not_extend_the_bound() {
    use std::sync::atomic::{AtomicU32, Ordering};

    let runs = AtomicU32::new(0);
    let error = repeat_conflicts(|_| {
        let run = runs.fetch_add(1, Ordering::SeqCst) + 1;
        let number = if run == 10 { 1665 } else { DEADLOCK };
        async move { Err::<(), _>(Failure::classify(Some(number), ChallengeError::NotFound)) }
    })
    .await;
    assert_eq!(error, Err(ChallengeError::NotFound));
    assert_eq!(runs.load(Ordering::SeqCst), 10);
}

/// Two statements in one packet can wait for ever: see [`begin`].
#[test]
fn the_isolation_level_is_one_statement_of_its_own() {
    assert!(!BEGIN_AGAIN.contains(';'), "{BEGIN_AGAIN}");
}
