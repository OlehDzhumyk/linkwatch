//! The interface that our speed test loads now (task 0354). The speed test runs on one interface
//! at a time (`speed_loop`), so only the samples of that interface are own activity: a real
//! outage on another path in the same window stays network evidence (owner, 2026-12-07).

use std::sync::{Arc, Mutex};

/// The interface of the running speed test, shared by the speed loop and its readers.
#[derive(Clone, Default)]
pub(crate) struct SpeedTestFlag(Arc<Mutex<Option<String>>>);

/// Clears the flag when the test on its interface ends (also on an early return).
pub(crate) struct SpeedTestGuard(SpeedTestFlag);

impl SpeedTestFlag {
    /// Marks `iface` as loaded by our speed test until the guard drops.
    pub(crate) fn enter(&self, iface: &str) -> SpeedTestGuard {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(iface.to_string());
        SpeedTestGuard(self.clone())
    }

    /// The interface that the speed test loads now.
    pub(crate) fn iface(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// A speed test runs on some interface: work that would disturb it waits.
    pub(crate) fn any(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }
}

impl Drop for SpeedTestGuard {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_names_the_tested_interface_until_the_guard_drops() {
        let flag = SpeedTestFlag::default();
        assert_eq!((flag.iface(), flag.any()), (None, false));
        let guard = flag.enter("wlo1");
        assert_eq!((flag.iface().as_deref(), flag.any()), (Some("wlo1"), true));
        drop(guard);
        assert_eq!((flag.iface(), flag.any()), (None, false));
    }
}
