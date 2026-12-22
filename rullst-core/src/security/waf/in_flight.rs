//! `[security] waf_max_body_bytes_in_flight`: one bound on the bytes of the
//! request bodies the WAF holds at once, from the first byte it reads of a
//! body until that body's screening ends.

use super::{MAX_INSPECTED_REQUEST_BYTES, Rule};
use axum::body::{Body, Bytes};
use http_body::Body as HttpBody;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The body bytes the WAF holds now. Only requests that a set
/// `waf_max_body_bytes_in_flight` covers are counted, so a process without
/// the setting never touches it.
static HELD: AtomicUsize = AtomicUsize::new(0);

/// The bytes one request's body holds against the bound, given back when
/// dropped.
#[derive(Debug)]
pub(super) struct Reservation<'a> {
    held: &'a AtomicUsize,
    limit: usize,
    bytes: usize,
}

impl Reservation<'_> {
    /// Adds `more` bytes to this body's share when the bound has room for
    /// them; otherwise takes nothing and returns `false`. The count never
    /// goes over the limit, even for a moment.
    pub(super) fn grow(&mut self, more: usize) -> bool {
        let limit = self.limit;
        let taken = self
            .held
            .try_update(Ordering::AcqRel, Ordering::Acquire, |held| {
                held.checked_add(more).filter(|total| *total <= limit)
            })
            .is_ok();
        if taken {
            self.bytes = self.bytes.saturating_add(more);
        }
        taken
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.held.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}

/// An empty reservation under `limit` bytes (the setting's value), or
/// `None` without one.
pub(super) fn reservation(limit: Option<u64>) -> Option<Reservation<'static>> {
    limit.map(|limit| reserve_from(&HELD, usize::try_from(limit).unwrap_or(usize::MAX)))
}

fn reserve_from(held: &AtomicUsize, limit: usize) -> Reservation<'_> {
    Reservation {
        held,
        limit,
        bytes: 0,
    }
}

/// Reads a whole inspected body of at most 1 MiB. Without a reservation it
/// reads as 13.0 did. With one, each frame is added to it as it arrives,
/// and a frame the bound has no room for refuses the request with
/// [`Rule::BodyScreeningBusy`]; the bytes already read stay counted until
/// the reservation is dropped.
pub(super) async fn read_body(
    mut body: Body,
    reservation: Option<&mut Reservation<'_>>,
) -> Result<Bytes, Rule> {
    let Some(reservation) = reservation else {
        return axum::body::to_bytes(body, MAX_INSPECTED_REQUEST_BYTES)
            .await
            .map_err(|_| Rule::BodyUnreadable);
    };
    let mut chunks: Vec<Bytes> = Vec::new();
    let mut length = 0_usize;
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let Ok(data) = frame.map_err(|_| Rule::BodyUnreadable)?.into_data() else {
            continue;
        };
        length = length.saturating_add(data.len());
        if length > MAX_INSPECTED_REQUEST_BYTES {
            return Err(Rule::BodyUnreadable);
        }
        if !reservation.grow(data.len()) {
            return Err(Rule::BodyScreeningBusy);
        }
        chunks.push(data);
    }
    Ok(Bytes::from(chunks.concat()))
}

/// Requests in this crate's tests that set the bound run one at a time,
/// because they share [`HELD`].
#[cfg(test)]
pub(super) static TEST_SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The body bytes held now.
#[cfg(test)]
pub(super) fn held() -> usize {
    HELD.load(Ordering::Acquire)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_taken_up_to_the_limit_and_given_back_when_dropped() {
        let held = AtomicUsize::new(0);
        let mut first = reserve_from(&held, 10);
        assert!(first.grow(4));
        assert!(first.grow(2));
        let mut second = reserve_from(&held, 10);
        assert!(second.grow(4), "exactly the limit");
        assert_eq!(held.load(Ordering::Acquire), 10);
        assert!(!second.grow(1));
        assert_eq!(held.load(Ordering::Acquire), 10, "a refusal takes nothing");
        drop(first);
        assert_eq!(held.load(Ordering::Acquire), 4);
        assert!(second.grow(6));
        drop(second);
        assert_eq!(held.load(Ordering::Acquire), 0);
    }

    #[test]
    fn a_share_that_would_overflow_is_refused() {
        let held = AtomicUsize::new(0);
        let mut reservation = reserve_from(&held, usize::MAX);
        assert!(reservation.grow(usize::MAX));
        assert!(!reservation.grow(1));
        drop(reservation);
        assert_eq!(held.load(Ordering::Acquire), 0);
    }

    #[test]
    fn without_a_limit_there_is_no_reservation() {
        assert!(reservation(None).is_none());
        let reserved = reservation(Some(64)).expect("a reservation");
        assert_eq!((reserved.limit, reserved.bytes), (64, 0));
    }

    #[tokio::test]
    async fn a_body_is_read_whole_or_refused_at_the_frame_that_does_not_fit() {
        let held = AtomicUsize::new(0);
        let chunks = || {
            Body::from_stream(futures_util::stream::iter(["ab", "cd", "ef"].map(
                |chunk| Ok::<_, std::io::Error>(Bytes::from_static(chunk.as_bytes())),
            )))
        };
        let mut roomy = reserve_from(&held, 6);
        assert_eq!(
            &read_body(chunks(), Some(&mut roomy)).await.unwrap()[..],
            b"abcdef"
        );
        assert_eq!(held.load(Ordering::Acquire), 6);
        drop(roomy);

        let mut tight = reserve_from(&held, 5);
        assert_eq!(
            read_body(chunks(), Some(&mut tight)).await,
            Err(Rule::BodyScreeningBusy)
        );
        assert_eq!(
            held.load(Ordering::Acquire),
            4,
            "the frames read stay counted"
        );
        drop(tight);
        assert_eq!(held.load(Ordering::Acquire), 0);

        let single = Body::from("one frame");
        let mut reserved = reserve_from(&held, 64);
        assert_eq!(
            &read_body(single, Some(&mut reserved)).await.unwrap()[..],
            b"one frame"
        );
        assert_eq!(
            read_body(chunks(), None).await.unwrap(),
            Bytes::from_static(b"abcdef")
        );
    }

    #[tokio::test]
    async fn a_body_over_one_mebibyte_is_refused_as_too_large() {
        let held = AtomicUsize::new(0);
        let mut reservation = reserve_from(&held, usize::MAX);
        let body = Body::from(vec![b'a'; MAX_INSPECTED_REQUEST_BYTES + 1]);
        assert_eq!(
            read_body(body, Some(&mut reservation)).await,
            Err(Rule::BodyUnreadable)
        );
        assert_eq!(
            held.load(Ordering::Acquire),
            0,
            "nothing over the limit is taken"
        );
        let body = Body::from(vec![b'a'; MAX_INSPECTED_REQUEST_BYTES]);
        assert!(read_body(body, Some(&mut reservation)).await.is_ok());
    }
}
