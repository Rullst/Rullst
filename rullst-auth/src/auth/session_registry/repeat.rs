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

/// The attempts of one operation.
pub(super) struct Attempts {
    made: u32,
    before: Option<&'static str>,
    begin_again: Option<&'static str>,
}

impl Attempts {
    pub(super) fn new() -> Self {
        Self {
            made: 1,
            before: None,
            begin_again: Some(BEGIN_AGAIN),
        }
    }

    /// The statement to run before the `BEGIN` of this attempt.
    pub(super) fn before(&self) -> Option<&'static str> {
        self.before
    }

    /// Whether to try again after `refusal`.
    pub(super) fn again(&mut self, refusal: Refusal) -> bool {
        match refusal {
            Refusal::Conflict => self.before = self.begin_again,
            Refusal::Isolation if self.before.is_some() => {
                self.begin_again = None;
                self.before = None;
            }
            _ => return false,
        }
        self.made += 1;
        self.made <= ATTEMPTS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conflict_is_tried_ten_times_and_then_reported() {
        let mut attempts = Attempts::new();
        assert_eq!(attempts.before(), None);
        for _ in 1..10 {
            assert!(attempts.again(Refusal::Conflict));
            assert_eq!(attempts.before(), Some(BEGIN_AGAIN));
        }
        assert!(!attempts.again(Refusal::Conflict));
    }

    #[test]
    fn a_refused_isolation_level_is_not_asked_for_again() {
        let mut attempts = Attempts::new();
        assert!(!attempts.again(Refusal::Isolation));
        assert!(!attempts.again(Refusal::Other));
        assert!(attempts.again(Refusal::Conflict));
        assert!(attempts.again(Refusal::Isolation));
        assert_eq!(attempts.before(), None);
        assert!(attempts.again(Refusal::Conflict));
        assert_eq!(attempts.before(), None);
    }
}
