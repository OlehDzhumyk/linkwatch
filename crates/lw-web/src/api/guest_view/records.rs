//! The guest rule of each record type: which group strips it (`sample.rs`, `wifi.rs`, `host.rs`,
//! `counters.rs`, `events.rs`). Every type and every field is named, with no `_` arm and no `..`
//! (see the parent module).

use super::counters::strip_counters;
use super::events::strip_event;
use super::host::{strip_host, strip_router, strip_speed};
use super::sample::strip_sample;
use super::wifi::{drop_network_ids, strip_scan, strip_survey};
use crate::api::guest_names::GuestNames;
use crate::model::{ChannelLoad, LanSample, Record};

/// Takes from `rec` every value that only the owner may see; `names`: the names of places.
pub(super) fn strip(rec: &mut Record, names: &GuestNames) {
    match rec {
        Record::Sample(s) => strip_sample(s),
        Record::Event(ev) => strip_event(ev, names),
        Record::Wifi(w) => drop_network_ids(w),
        Record::Scan(r) => strip_scan(r),
        Record::Router(r) => strip_router(r),
        Record::Speed(r) => strip_speed(r),
        Record::Host(h) => strip_host(h),
        Record::Counters(c) => strip_counters(c),
        Record::Survey { iface: _, entries } => entries.iter_mut().for_each(strip_survey),
        // As stored: numbers of the radio and of the LAN, with no address and no network name.
        Record::ChannelLoad(ChannelLoad {
            iface: _,
            freq_mhz: _,
            noise_dbm: _,
            busy_pct: _,
            rx_pct: _,
            tx_pct: _,
            interval_ms: _,
            ext_busy_pct: _,
            bss_rx_pct: _,
        })
        | Record::Heartbeat { uptime_s: _ }
        | Record::Lan(LanSample { iface: _, prefix_len: _, probed: _, ping_alive: _, arp_alive: _, unique_seen: _ })
        // `Unknown` holds no field.
        | Record::Unknown => {}
    }
}
