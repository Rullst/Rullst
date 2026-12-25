//! The trap paths of the `HoneypotLayer`s (`rullst-security`) of this
//! process, so that `Server` can name at start-up one that does not reach
//! its layer.

use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The trap list of every layer still in use. A list is dropped with the
/// last router, layer and `HoneypotState` that hold it.
static TRAPS: Mutex<Vec<Weak<Vec<String>>>> = Mutex::new(Vec::new());

/// Called by `rullst_security::HoneypotLayer` with its trap paths each time
/// it wraps a service. Not part of the public API.
#[doc(hidden)]
pub fn note_honeypot_layer(traps: &Arc<Vec<String>>) {
    let mut noted = TRAPS.lock().unwrap_or_else(PoisonError::into_inner);
    // A router wraps each of its routes with the same list.
    if noted
        .iter()
        .any(|known| std::ptr::eq(known.as_ptr(), Arc::as_ptr(traps)))
    {
        return;
    }
    noted.retain(|known| known.strong_count() > 0);
    noted.push(Arc::downgrade(traps));
}

/// The trap lists of the layers in use, whatever router they wrap.
pub(crate) fn honeypot_traps() -> Vec<Arc<Vec<String>>> {
    TRAPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter_map(Weak::upgrade)
        .collect()
}

/// Held by each test that notes a list or reads them all.
#[cfg(test)]
pub(crate) static TEST_TRAPS_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn stored() -> usize {
        TRAPS.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    #[test]
    fn a_trap_list_is_noted_once_and_only_while_it_is_in_use() {
        let _guard = TEST_TRAPS_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert!(honeypot_traps().is_empty());
        let first = Arc::new(vec!["/.env".to_string()]);
        let second = Arc::new(vec!["/old-admin".to_string()]);
        note_honeypot_layer(&first);
        note_honeypot_layer(&second);
        note_honeypot_layer(&first);
        assert_eq!(honeypot_traps(), [first.clone(), second.clone()]);

        drop(first);
        assert_eq!(honeypot_traps(), std::slice::from_ref(&second));
        // The next layer removes the entry of the dropped one.
        assert_eq!(stored(), 2);
        let third = Arc::new(vec!["/.git/config".to_string()]);
        note_honeypot_layer(&third);
        assert_eq!(stored(), 2);
        assert_eq!(honeypot_traps(), [second, third]);
    }
}
