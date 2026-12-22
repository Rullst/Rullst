//! Which order each paid InfinitePay transaction confirmed, kept per process.
//!
//! `payment_check` answers `paid` only for the `order_nsu`, `transaction_nsu`
//! and `slug` InfinitePay issued together (checked live on 15 December 2026),
//! but its answer echoes none of them. This record is a local second check:
//! once a transaction confirmed one order, it never confirms another, even if
//! the provider's answer were wrong.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Paid transactions remembered by one process, across all handles. Only
/// payments InfinitePay confirmed are recorded, so each entry is a real
/// payment.
const CAPACITY: usize = 65_536;

/// One handle's paid transactions, oldest first.
#[derive(Default)]
struct HandleRecord {
    orders: HashMap<String, String>,
    arrival: VecDeque<String>,
}

pub(super) struct Bindings {
    capacity: usize,
    total: usize,
    handles: HashMap<String, HandleRecord>,
}

impl Bindings {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            capacity,
            total: 0,
            handles: HashMap::new(),
        }
    }

    /// Records that `transaction` of `handle` confirmed `reference`. Returns
    /// `false`, recording nothing, when the transaction already confirmed
    /// another order; confirming the same order again returns `true`.
    ///
    /// The handle and the transaction are compared without ASCII letter case.
    /// When the record is full, the handle holding the most transactions
    /// forgets its oldest one (the handle being recorded, on a tie), so one
    /// merchant's volume never pushes out a smaller merchant's entries.
    pub(super) fn bind(&mut self, handle: &str, transaction: &str, reference: &str) -> bool {
        let handle = handle.to_ascii_lowercase();
        let transaction = transaction.to_ascii_lowercase();
        if let Some(bound) = self
            .handles
            .get(&handle)
            .and_then(|record| record.orders.get(&transaction))
        {
            return bound == reference;
        }
        while self.total >= self.capacity && self.forget_one(&handle) {}
        let record = self.handles.entry(handle).or_default();
        record.arrival.push_back(transaction.clone());
        record.orders.insert(transaction, reference.to_owned());
        self.total += 1;
        true
    }

    /// Forgets the oldest transaction of the largest handle, preferring
    /// `recording` on a tie. Returns `false` when there is nothing to forget.
    fn forget_one(&mut self, recording: &str) -> bool {
        let Some(largest) = self
            .handles
            .iter()
            .max_by_key(|(handle, record)| (record.arrival.len(), handle.as_str() == recording))
            .map(|(handle, _)| handle.clone())
        else {
            return false;
        };
        let Some(record) = self.handles.get_mut(&largest) else {
            return false;
        };
        if let Some(oldest) = record.arrival.pop_front() {
            record.orders.remove(&oldest);
            self.total -= 1;
        }
        if record.arrival.is_empty() {
            self.handles.remove(&largest);
        }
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
