//! The state of home mode for one request: the record, the facts of the live state and the boot clock
//! go to the rules of `lw_core::home_network`.

use crate::home::HomeStore;
use crate::home_network::{HomeRequest, HomeState, HomeView};
use crate::live::LiveSnapshot;
use crate::model::HomeRecord;
use crate::token::Access;
use crate::{AppState, Peer};
use chrono::{DateTime, Utc};

/// The rules at this moment. The caller holds the read lock of `s`, so the clock is read after the
/// facts: facts from the future are unknown.
pub(crate) fn view<'a>(store: &HomeStore, record: Option<&'a HomeRecord>, s: &'a LiveSnapshot) -> HomeView<'a> {
    HomeView { record, facts: &s.home, scans: &s.last_scan, now_boot_ns: (store.boot_ns)() }
}

/// The state of a request from `peer`; `host`: a host request (`caller`). A server without an owner
/// token (open, locked) has no home mode (docs/design/home-mode.md §3).
pub(crate) fn request_state(st: &AppState, host: bool, peer: Peer) -> HomeState {
    let record = st.home.record().filter(|r| r.enabled && matches!(st.tokens.access(), Access::Token(_)));
    let (Some(record), Some(store)) = (record, st.home.store()) else { return HomeState::Off };
    let request = HomeRequest { host, peer: peer.ip, local: peer.local };
    st.live.read(|s| view(store, Some(&record), s).request_state(&request))
}

/// The longest time until the next scan of `iface`, in s; a measurement or another scan can move it.
/// None: `scan_s = 0`, so no scan comes.
pub(crate) fn next_scan_s(store: &HomeStore, s: &LiveSnapshot, iface: &str, now: DateTime<Utc>) -> Option<u64> {
    if store.scan_s == 0 {
        return None;
    }
    if s.last_scan.is_empty() {
        let up = s.started.and_then(|t| u64::try_from((now - t).num_seconds()).ok()).unwrap_or(0);
        // A scan that failed, or a new Wi-Fi path: the next one of the period.
        return Some(crate::limits::FIRST_SCAN_S.checked_sub(up).unwrap_or(store.scan_s));
    }
    let last = s.merged_scans(now).remove(iface);
    let age = last.and_then(|m| m.sightings.iter().filter(|x| x.in_last).map(|x| u64::from(x.age_s)).min());
    Some(store.scan_s.saturating_sub(age.unwrap_or(0)))
}
