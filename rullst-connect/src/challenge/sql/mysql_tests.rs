//! How often a MySQL transaction runs; `challenge_sql_servers` runs the SQL.

use super::*;

/// Runs `failure` for every attempt and returns the statements they began
/// with and the final error.
async fn attempts(failure: fn(ChallengeError) -> Failure) -> (Vec<Option<&'static str>>, String) {
    let mut begun = Vec::new();
    let error = repeat_conflicts(|begin_statement| {
        begun.push(begin_statement);
        assert!(begun.len() < 100, "unbounded");
        let attempt = begun.len();
        async move {
            Err::<(), _>(failure(ChallengeError::Invalid(match attempt {
                1 => "first",
                10 => "tenth",
                _ => "another",
            })))
        }
    })
    .await
    .unwrap_err();
    (begun, format!("{error:?}"))
}

#[tokio::test]
async fn only_conflicts_are_repeated_and_not_without_end() {
    let (begun, error) = attempts(Failure::Conflict).await;
    let mut expected = vec![Some(BEGIN_AGAIN); 10];
    expected[0] = None;
    assert_eq!(begun, expected);
    assert_eq!(error, r#"Invalid("tenth")"#);

    let (begun, error) = attempts(Failure::Other).await;
    assert_eq!(begun, [None]);
    assert_eq!(error, r#"Invalid("first")"#);
}
