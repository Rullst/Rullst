//! Which order each paid InfinitePay transaction confirmed, kept per process.
//!
//! `payment_check` answers `paid` only for the `order_nsu`, `transaction_nsu`
//! and `slug` InfinitePay issued together (checked live on 15 December 2026),
//! but its answer echoes none of them. This record is a local second check:
//! once a transaction confirmed one order, it never confirms another, even if
//! the provider's answer were wrong.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Paid transactions remembered by one process; the oldest is forgotten first.
/// Only payments InfinitePay confirmed are recorded, so each entry is a real
/// payment.
const CAPACITY: usize = 65_536;

/// Handle (InfiniteTag) and `transaction_nsu`.
type Key = (String, String);

pub(super) struct Bindings {
    capacity: usize,
    orders: HashMap<Key, String>,
    arrival: VecDeque<Key>,
}

impl Bindings {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            capacity,
            orders: HashMap::new(),
            arrival: VecDeque::new(),
        }
    }

    /// Records that `transaction` of `handle` confirmed `reference`. Returns
    /// `false`, recording nothing, when the transaction already confirmed
    /// another order; confirming the same order again returns `true`.
    pub(super) fn bind(&mut self, handle: &str, transaction: &str, reference: &str) -> bool {
        let key = (handle.to_owned(), transaction.to_owned());
        if let Some(bound) = self.orders.get(&key) {
            return bound == reference;
        }
        while self.orders.len() >= self.capacity {
            match self.arrival.pop_front() {
                Some(oldest) => {
                    self.orders.remove(&oldest);
                }
                None => break,
            }
        }
        self.arrival.push_back(key.clone());
        self.orders.insert(key, reference.to_owned());
        true
    }
}

/// [`Bindings::bind`] on the process-wide record shared by every
/// `InfinitePayProvider`, however the application builds or clones it.
pub(super) fn bind(handle: &str, transaction: &str, reference: &str) -> bool {
    static BINDINGS: OnceLock<Mutex<Bindings>> = OnceLock::new();
    BINDINGS
        .get_or_init(|| Mutex::new(Bindings::new(CAPACITY)))
        .lock()
        // The record stays consistent between statements, so a panic
        // elsewhere while it was held leaves nothing to repair.
        .unwrap_or_else(PoisonError::into_inner)
        .bind(handle, transaction, reference)
}
