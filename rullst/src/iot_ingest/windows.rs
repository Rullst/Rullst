//! Fixed rate windows of a bounded set of devices.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

struct RateWindow {
    started: Instant,
    requests: u32,
}

/// The rate windows of at most `capacity` devices.
///
/// `starts` lists every window start, oldest first, so whether a slot is free
/// is read from its front instead of from every window: a refusal looks at
/// one entry while that window lasts. An entry is examined again only until
/// its window ends, then it is removed, so expiry costs one step per window
/// ever started, however often a refused device retries.
pub(super) struct RateWindows {
    window: Duration,
    limit: u32,
    capacity: usize,
    devices: HashMap<Arc<str>, RateWindow>,
    starts: VecDeque<(Instant, Arc<str>)>,
    /// Entries of `starts` looked at so far.
    #[cfg(test)]
    pub(super) examined: usize,
}

impl RateWindows {
    pub(super) fn new(limit: u32, window: Duration, capacity: usize) -> Self {
        Self {
            window,
            limit,
            capacity,
            devices: HashMap::new(),
            starts: VecDeque::new(),
            #[cfg(test)]
            examined: 0,
        }
    }

    /// Counts one request of `device_id`, or returns how long to wait.
    pub(super) fn admit(&mut self, device_id: &str, now: Instant) -> Result<(), Duration> {
        // Callers read the clock before they wait for the lock. Never going
        // back behind the last start keeps `starts` in order.
        let now = self.starts.back().map_or(now, |(last, _)| now.max(*last));
        if let Some(window) = self.devices.get_mut(device_id) {
            let elapsed = now.duration_since(window.started);
            if elapsed < self.window {
                if window.requests >= self.limit {
                    return Err(self.window.saturating_sub(elapsed));
                }
                window.requests += 1;
                return Ok(());
            }
        } else {
            while self.devices.len() >= self.capacity {
                if !self.drop_oldest_expired(now) {
                    return Err(self.window);
                }
            }
        }
        self.start(device_id, now);
        Ok(())
    }

    fn start(&mut self, device_id: &str, now: Instant) {
        let id: Arc<str> = device_id.into();
        let window = RateWindow {
            started: now,
            requests: 1,
        };
        self.devices.insert(Arc::clone(&id), window);
        self.starts.push_back((now, id));
        // Two for the one added, so entries of ended windows never pile up.
        for _ in 0..2 {
            if !self.drop_oldest_expired(now) {
                break;
            }
        }
    }

    /// Removes the oldest start if its window has ended, with its device
    /// unless that one has started another window since.
    fn drop_oldest_expired(&mut self, now: Instant) -> bool {
        #[cfg(test)]
        {
            self.examined += 1;
        }
        let Some((started, id)) = self
            .starts
            .pop_front_if(|(started, _)| now.duration_since(*started) >= self.window)
        else {
            return false;
        };
        if self
            .devices
            .get(&id)
            .is_some_and(|window| window.started == started)
        {
            self.devices.remove(&id);
        }
        true
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
