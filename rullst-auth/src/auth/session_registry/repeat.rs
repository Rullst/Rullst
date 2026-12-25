//! Repeats what MySQL or MariaDB refused because of a concurrent transaction,
//! as `rullst-connect`'s `SqlChallengeStore` does. Nothing of a refused
//! attempt is kept, so no work is done twice.

/// How often an operation runs before a conflict is the caller's error.
const ATTEMPTS: u32 = 10;

/// What an attempt after a conflict sets before it begins. The first one uses
/// the server's default, normally `REPEATABLE READ`, where MariaDB refuses
/// rows newer than the transaction's first read; without that, sign-ins of
/// one account wait for each other's row locks instead.
const BEGIN_AGAIN: &str = "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";

/// Why the database refused an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A concurrent transaction: the same attempt can succeed now.
    Conflict,
    /// The server does not log changes made at the attempt's isolation level.
    Isolation,
    Other,
}

/// Runs `attempt` until it succeeds, fails for another reason than a
/// concurrent transaction, or was refused [`ATTEMPTS`] times. It receives the
/// statement to run before its `BEGIN`.
pub(super) async fn repeat<T, F>(
    refusal: impl Fn(&sqlx::Error) -> Refusal,
    mut attempt: impl FnMut(Option<&'static str>) -> F,
) -> Result<T, sqlx::Error>
where
    F: Future<Output = Result<T, sqlx::Error>>,
{
    let mut before = None;
    let mut begin_again = Some(BEGIN_AGAIN);
    for _ in 1..ATTEMPTS {
        let error = match attempt(before).await {
            Ok(done) => return Ok(done),
            Err(error) => error,
        };
        match refusal(&error) {
            Refusal::Conflict => before = begin_again,
            Refusal::Isolation if before.is_some() => {
                begin_again = None;
                before = None;
            }
            _ => return Err(error),
        }
    }
    attempt(before).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use Refusal::{Conflict, Isolation, Other};

    /// Refuses the attempts as listed and lets the next one succeed: the
    /// result, and what each attempt had to run before its `BEGIN`.
    async fn run(refusals: &[Refusal]) -> (bool, Vec<Option<&'static str>>) {
        let mut begun = Vec::new();
        let refusal = |error: &sqlx::Error| match error {
            sqlx::Error::Protocol(index) => refusals[index.parse::<usize>().unwrap()],
            other => panic!("{other}"),
        };
        let result = repeat(refusal, |before| {
            begun.push(before);
            let index = begun.len() - 1;
            std::future::ready(if index < refusals.len() {
                Err(sqlx::Error::Protocol(index.to_string()))
            } else {
                Ok(())
            })
        })
        .await;
        (result.is_ok(), begun)
    }

    #[tokio::test]
    async fn a_conflict_is_tried_ten_times_and_then_reported() {
        assert_eq!(run(&[]).await, (true, vec![None]));
        let mut begun = vec![None];
        begun.extend([Some(BEGIN_AGAIN); 9]);
        assert_eq!(run(&[Conflict; 9]).await, (true, begun.clone()));
        assert_eq!(run(&[Conflict; 10]).await, (false, begun));
    }

    #[tokio::test]
    async fn another_failure_is_reported_at_once() {
        assert_eq!(run(&[Other]).await, (false, vec![None]));
        assert_eq!(run(&[Isolation]).await, (false, vec![None]));
        let begun = vec![None, Some(BEGIN_AGAIN)];
        assert_eq!(run(&[Conflict, Other]).await, (false, begun));
    }

    #[tokio::test]
    async fn a_refused_isolation_level_is_not_asked_for_again() {
        let begun = vec![None, Some(BEGIN_AGAIN), None, None];
        let refusals = [Conflict, Isolation, Conflict];
        assert_eq!(run(&refusals).await, (true, begun));
    }
}
