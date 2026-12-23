//! The guest rules of the records: what a reader that is not the owner loses of each record type.
//! Every type is named, with no `_` arm (see the parent module).

use super::events::strip_event;
use super::{hide_addresses, scrub_in_place};
use crate::model::{Record, Sample, ScanReport, SpeedResult, WifiStation};

/// Takes from `rec` every value that only the owner may see.
pub(super) fn strip(rec: &mut Record) {
    match rec {
        Record::Sample(s) => strip_sample(s),
        Record::Event(ev) => strip_event(ev),
        Record::Wifi(w) => drop_network_ids(w),
        Record::Scan(r) => strip_scan(r),
        Record::Router(r) => r.model = None,
        Record::Speed(r) => strip_speed(r),
        // As stored: radio, host and LAN counts hold no address, network name or model.
        Record::Survey { .. }
        | Record::ChannelLoad(_)
        | Record::Heartbeat { .. }
        | Record::Host(_)
        | Record::Lan(_)
        | Record::Counters(_)
        | Record::Unknown => {}
    }
}

/// The addresses of the link and the address of the DNS server asked.
pub(super) fn strip_sample(s: &mut Sample) {
    // An unread link stays `null`: it has no address, and "no link" would be a wrong fact.
    s.link.iter_mut().for_each(hide_addresses);
    if let Some(d) = s.dns.as_mut() {
        d.server = None;
    }
}

/// The URL and the error can hold the address of the test server (a LAN host, task 0540 f10).
pub(super) fn strip_speed(r: &mut SpeedResult) {
    scrub_in_place(&mut r.url);
    r.err.iter_mut().for_each(scrub_in_place);
}

pub(super) fn drop_network_ids(w: &mut WifiStation) {
    (w.ssid, w.bssid) = (None, None);
}

/// Every network of a scan loses its name and BSSID (the BSSID becomes empty: it is not optional).
pub(super) fn strip_scan(r: &mut ScanReport) {
    for b in &mut r.bss {
        (b.ssid, b.bssid) = (None, String::new());
    }
}
