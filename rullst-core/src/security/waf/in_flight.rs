//! `[security] waf_max_bodies_in_flight`: one bound on the request bodies
//! the WAF holds at once, from before it reads a body until its screening
//! ends.

use super::Rule;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The bodies the WAF holds now. Only requests that a set
/// `waf_max_bodies_in_flight` covers are counted, so a process without the
/// setting never touches it.
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);

/// A place among the bodies in flight, given back when dropped.
#[derive(Debug)]
pub(super) struct Slot<'a> {
    count: &'a AtomicUsize,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A place for one more body when `limit` is set: `Ok(None)` without a
/// limit, a [`Slot`] while fewer than `limit` bodies are held, and
/// [`Rule::BodyScreeningBusy`] otherwise.
pub(super) fn admit(limit: Option<usize>) -> Result<Option<Slot<'static>>, Rule> {
    match limit {
        None => Ok(None),
        Some(limit) => take(&IN_FLIGHT, limit)
            .map(Some)
            .ok_or(Rule::BodyScreeningBusy),
    }
}

/// One place of `count` when fewer than `limit` are taken. The count never
/// goes over `limit`, even for a moment, so a request is refused only when
/// `limit` bodies are really held.
fn take(count: &AtomicUsize, limit: usize) -> Option<Slot<'_>> {
    count
        .try_update(Ordering::AcqRel, Ordering::Acquire, |held| {
            (held < limit).then(|| held.saturating_add(1))
        })
        .ok()
        .map(|_| Slot { count })
}

/// Requests in this crate's tests that set the limit run one at a time,
/// because they share [`IN_FLIGHT`].
#[cfg(test)]
pub(super) static TEST_SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The bodies held now.
#[cfg(test)]
pub(super) fn held() -> usize {
    IN_FLIGHT.load(Ordering::Acquire)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn places_are_taken_up_to_the_limit_and_given_back_when_dropped() {
        let count = AtomicUsize::new(0);
        let first = take(&count, 2).expect("first place");
        let second = take(&count, 2).expect("second place");
        assert_eq!(count.load(Ordering::Acquire), 2);
        assert!(take(&count, 2).is_none());
        assert_eq!(count.load(Ordering::Acquire), 2, "a refusal takes nothing");
        drop(first);
        assert_eq!(count.load(Ordering::Acquire), 1);
        let third = take(&count, 2).expect("a place given back is taken again");
        drop((second, third));
        assert_eq!(count.load(Ordering::Acquire), 0);
    }

    #[test]
    fn a_limit_of_one_admits_one_body() {
        let count = AtomicUsize::new(0);
        let only = take(&count, 1).expect("one place");
        assert!(take(&count, 1).is_none());
        drop(only);
        assert!(take(&count, 1).is_some());
    }

    #[test]
    fn without_a_limit_nothing_is_counted() {
        assert!(admit(None).expect("admitted").is_none());
    }
}
