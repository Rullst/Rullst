//! Bounded honeypot ban list with expiry-ordered eviction.
//!
//! Lookups touch only the requested peer. Expired bans are pruned from the
//! front of an expiry-ordered index when a ban is inserted or counted, so no
//! operation scans every retained ban.

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::time::Instant;

#[derive(Debug, Default)]
pub(super) struct BanList {
    expires: HashMap<IpAddr, Instant>,
    /// `(expiry, peer)` pairs; the first entry expires soonest.
    order: BTreeSet<(Instant, IpAddr)>,
}

impl BanList {
    /// Returns whether `ip` has an active ban, removing only its own expired entry.
    pub(super) fn is_banned(&mut self, ip: IpAddr, now: Instant) -> bool {
        let Some(&expires_at) = self.expires.get(&ip) else {
            return false;
        };
        if expires_at > now {
            return true;
        }
        self.expires.remove(&ip);
        self.order.remove(&(expires_at, ip));
        false
    }

    /// Inserts or refreshes a ban, evicting the soonest-expiring bans at capacity.
    pub(super) fn insert(&mut self, ip: IpAddr, expires_at: Instant, capacity: usize) {
        if let Some(previous) = self.expires.insert(ip, expires_at) {
            self.order.remove(&(previous, ip));
        } else {
            while self.expires.len() > capacity {
                let Some((_, evicted)) = self.order.pop_first() else {
                    break;
                };
                self.expires.remove(&evicted);
            }
        }
        self.order.insert((expires_at, ip));
    }

    /// Ends the ban of `ip` and returns whether it was still active.
    pub(super) fn remove(&mut self, ip: IpAddr, now: Instant) -> bool {
        let Some(expires_at) = self.expires.remove(&ip) else {
            return false;
        };
        self.order.remove(&(expires_at, ip));
        expires_at > now
    }

    /// Removes every expired ban, starting with the soonest expiry.
    pub(super) fn prune_expired(&mut self, now: Instant) {
        while let Some(&(expires_at, ip)) = self.order.first() {
            if expires_at > now {
                break;
            }
            self.order.pop_first();
            self.expires.remove(&ip);
        }
    }

    pub(super) fn len(&self) -> usize {
        self.expires.len()
    }
}

/// The ban lists of every honeypot state in the process. They share one
/// telemetry store, so lifting a ban in one has to look at the others.
pub(super) mod registry {
    use super::BanList;
    use std::net::IpAddr;
    use std::sync::{Arc, Mutex, PoisonError, Weak};
    use std::time::Instant;

    static LISTS: Mutex<Vec<Weak<Mutex<BanList>>>> = Mutex::new(Vec::new());

    pub(in crate::honey) fn new_list() -> Arc<Mutex<BanList>> {
        let list = Arc::new(Mutex::new(BanList::default()));
        let mut lists = LISTS.lock().unwrap_or_else(PoisonError::into_inner);
        lists.retain(|list| list.strong_count() > 0);
        lists.push(Arc::downgrade(&list));
        list
    }

    /// Whether any state still refuses `key`; a poisoned one refuses everyone.
    pub(in crate::honey) fn any_bans(key: IpAddr) -> bool {
        let lists: Vec<_> = LISTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        let now = Instant::now();
        lists.iter().any(|list| match list.lock() {
            Ok(mut bans) => bans.is_banned(key, now),
            Err(_) => true,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dropped_states_leave_the_registry() {
            let kept = new_list();
            let dropped = Arc::downgrade(&new_list());
            assert!(dropped.upgrade().is_none());
            let _next = new_list();
            let lists = LISTS.lock().expect("registry");
            assert!(!lists.iter().any(|list| list.ptr_eq(&dropped)));
            assert!(lists.iter().any(|list| list.ptr_eq(&Arc::downgrade(&kept))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_ban_ends_at_its_expiry_instant() {
        let peer: IpAddr = "192.0.2.1".parse().expect("peer address");
        let expires_at = Instant::now() + Duration::from_secs(60);

        let mut bans = BanList::default();
        bans.insert(peer, expires_at, 4);
        assert!(bans.is_banned(peer, expires_at - Duration::from_secs(1)));
        assert!(!bans.is_banned(peer, expires_at));
        assert_eq!(bans.len(), 0);

        bans.insert(peer, expires_at, 4);
        bans.prune_expired(expires_at - Duration::from_secs(1));
        assert_eq!(bans.len(), 1);
        bans.prune_expired(expires_at);
        assert_eq!(bans.len(), 0);
    }

    #[test]
    fn a_removed_ban_leaves_no_entry_behind() {
        let peer: IpAddr = "192.0.2.1".parse().expect("peer address");
        let expires_at = Instant::now() + Duration::from_secs(60);
        let before = expires_at - Duration::from_secs(1);

        let mut bans = BanList::default();
        bans.insert(peer, expires_at, 4);
        assert!(bans.remove(peer, before));
        assert!(!bans.is_banned(peer, before));
        assert!(bans.order.is_empty());
        assert!(!bans.remove(peer, before));

        bans.insert(peer, expires_at, 4);
        assert!(!bans.remove(peer, expires_at));
        assert_eq!(bans.len(), 0);
    }
}
