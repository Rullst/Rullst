//! Opt-in suppression that ignores the ASCII case of the local part.

use super::{
    MutableSuppressionStore, SuppressionError, SuppressionEvent, SuppressionRecord,
    SuppressionStore, normalize_recipient,
};
use sha2::{Digest, Sha256};

/// Wraps a store so that suppressing `alice@example.com` also blocks
/// `Alice@example.com`, and the reverse (since 13.1).
///
/// The stores key a recipient by its exact local part, which RFC 5321 allows
/// to be case-sensitive; few mail systems use that. This wrapper leaves those
/// keys as they are: it records every event under the address as written and,
/// when that differs, under its lowercase form too, and it looks up both. The
/// second record counts toward the store's recipient and event limits.
///
/// Use it where events are recorded and in the
/// [`SuppressionGuard`](super::SuppressionGuard). An entry recorded without it
/// for an address with uppercase letters keeps blocking that exact spelling
/// only, until an event for the address is recorded through the wrapper.
#[derive(Clone, Debug)]
pub struct CaseInsensitiveSuppressionStore<S> {
    store: S,
}

impl<S> CaseInsensitiveSuppressionStore<S> {
    /// Wraps `store`; its existing entries stay in force.
    pub const fn new(store: S) -> Self {
        Self { store }
    }

    /// Returns the wrapped store.
    pub const fn store(&self) -> &S {
        &self.store
    }
}

impl<S: SuppressionStore> SuppressionStore for CaseInsensitiveSuppressionStore<S> {
    async fn lookup(&self, recipient: &str) -> Result<Option<SuppressionRecord>, SuppressionError> {
        let exact = normalize_recipient(recipient)?;
        if let Some(record) = self.store.lookup(&exact).await? {
            return Ok(Some(record));
        }
        let lowercase = exact.to_ascii_lowercase();
        if lowercase == exact {
            return Ok(None);
        }
        self.store.lookup(&lowercase).await
    }
}

impl<S: MutableSuppressionStore> MutableSuppressionStore for CaseInsensitiveSuppressionStore<S> {
    /// Records the event, and its lowercase copy when the address has
    /// uppercase letters. If the second write fails the call fails, and
    /// recording the same event again completes it.
    async fn record(&self, event: SuppressionEvent) -> Result<SuppressionRecord, SuppressionError> {
        let record = self.store.record(event.clone()).await?;
        let lowercase = event.recipient.to_ascii_lowercase();
        if lowercase != event.recipient {
            let copy = SuppressionEvent {
                event_id: lowercase_event_id(&event.event_id),
                recipient: lowercase,
                ..event
            };
            self.store.record(copy).await?;
        }
        Ok(record)
    }
}

/// A store keeps one recipient per event ID, so the copy needs its own ID,
/// derived so that a redelivered event repeats it. The digest keeps it within
/// the length and characters an event ID may have.
fn lowercase_event_id(event_id: &str) -> String {
    let digest = Sha256::digest(event_id.as_bytes());
    let mut id = String::from("lowercase-");
    for byte in digest {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::{MailDriver, MemoryDriver};
    use crate::{InMemorySuppressionStore, MailError, Message, SuppressionGuard};
    use crate::{SuppressionReason, suppression::unix_time};

    fn bounce(event_id: &str, recipient: &str) -> SuppressionEvent {
        let now = unix_time().expect("clock");
        SuppressionEvent::try_new(
            "resend",
            event_id,
            recipient,
            SuppressionReason::HardBounce,
            now,
        )
        .expect("event")
    }

    async fn blocked<S: SuppressionStore>(store: &S, recipient: &str) -> bool {
        store.lookup(recipient).await.expect("lookup").is_some()
    }

    #[tokio::test]
    async fn a_suppression_blocks_every_spelling_of_the_local_part() {
        for (recorded, sent) in [
            ("alice@example.com", "Alice@example.com"),
            ("Alice@example.com", "alice@example.com"),
            ("Alice@example.com", "ALICE@Example.com"),
        ] {
            let store = InMemorySuppressionStore::new(8, 8).expect("store");
            let store = CaseInsensitiveSuppressionStore::new(store);
            store
                .record(bounce("evt-1", recorded))
                .await
                .expect("event");

            let (driver, messages) = MemoryDriver::isolated();
            let guard = SuppressionGuard::new(driver, store);
            let message = Message::new().to(sent).subject("hello").text("body");
            assert!(
                matches!(
                    guard.send(&message).await,
                    Err(MailError::SuppressedRecipient { .. })
                ),
                "{recorded} then {sent}"
            );
            let other = message.to("alice+news@example.com");
            assert!(guard.send(&other).await.is_ok());
            assert_eq!(messages.lock().expect("messages").len(), 1);
        }
    }

    #[tokio::test]
    async fn entries_recorded_without_the_wrapper_stay_in_force() {
        let plain = InMemorySuppressionStore::new(8, 8).expect("store");
        let event = bounce("evt-1", "Alice@example.com");
        let stored = plain.record(event.clone()).await.expect("13.0 event");
        let wrapped = CaseInsensitiveSuppressionStore::new(plain.clone());
        assert!(blocked(&wrapped, "Alice@example.com").await);
        assert!(!blocked(&wrapped, "alice@example.com").await);

        // The provider's redelivery is still the same event, and completes it.
        for _ in 0..2 {
            assert_eq!(wrapped.record(event.clone()).await, Ok(stored.clone()));
        }
        assert!(blocked(&wrapped, "alice@example.com").await);
        let snapshot = wrapped.store().snapshot().expect("snapshot");
        assert_eq!((snapshot.recipients(), snapshot.events()), (2, 2));
        // A host that still uses the plain store keeps finding its own key.
        assert!(blocked(&plain, "Alice@example.com").await);
    }

    #[tokio::test]
    async fn a_lowercase_address_is_recorded_once() {
        let store = InMemorySuppressionStore::new(8, 8).expect("store");
        let store = CaseInsensitiveSuppressionStore::new(store);
        let event = bounce("evt-1", "alice@example.com");
        store.record(event).await.expect("event");
        let snapshot = store.store().snapshot().expect("snapshot");
        assert_eq!((snapshot.recipients(), snapshot.events()), (1, 1));
    }

    #[test]
    fn a_derived_event_id_is_valid_for_the_longest_event_id() {
        let id = lowercase_event_id(&"e".repeat(128));
        let now = unix_time().expect("clock");
        let reason = SuppressionReason::Manual;
        assert!(SuppressionEvent::try_new("admin", &id, "a@example.com", reason, now).is_ok());
        assert_ne!(id, lowercase_event_id("evt-1"));
    }
}
