//! The station details beyond signal and counters (task 0223 part a): the nested TX rate (MCS,
//! streams, width) and more `NL80211_STA_INFO_*` attributes of the GET_STATION reply.
//!
//! Every value is optional: a driver fills what it can (`iwlwifi`, `mt76` and `ath11k` most;
//! `brcmfmac` little). A missing or malformed attribute gives `None` for its own field only; it
//! never fails the station. No attribute that is absent becomes `Some(0)`.

use super::netlink::{Attr, find};
use super::nl80211::*;
use crate::model::WifiStation;

mod limits {
    /// Antenna chains kept. Client radios have 1-4 chains; a longer list is a driver quirk, and
    /// the per-antenna imbalance check needs the first few only.
    pub(super) const MAX_CHAINS: usize = 4;
    /// An HT MCS index above this is not a plain MCS (32 is the 40 MHz duplicate rate, 33-76 mix
    /// the modulation per stream): it has no single MCS and NSS to compare.
    pub(super) const HT_MAX_EQUAL_MODULATION_IDX: u8 = 31;
    /// An HT index counts 8 MCS values per spatial stream.
    pub(super) const HT_MCS_PER_STREAM: u8 = 8;
    /// The width of a rate with an MCS and no width flag (the base channel width).
    pub(super) const DEFAULT_RATE_WIDTH_MHZ: u16 = 20;
}

/// MCS, streams and width of one rate.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Rate {
    pub(super) mcs: Option<u8>,
    pub(super) nss: Option<u8>,
    pub(super) width_mhz: Option<u16>,
}

/// Sets the new optional fields of `st` from the STA_INFO attributes `info`.
pub(super) fn apply_details(info: &[Attr<'_>], st: &mut WifiStation) {
    let u32_of = |k| find(info, k).and_then(|a| a.u32());
    let u64_of = |k| find(info, k).and_then(|a| a.u64());
    let rate = find(info, STA_INFO_TX_BITRATE).and_then(|a| a.nested().ok()).map(|r| rate_of(&r)).unwrap_or_default();
    (st.tx_mcs, st.tx_nss, st.tx_rate_width_mhz) = (rate.mcs, rate.nss, rate.width_mhz);
    st.expected_tput_mbps = u32_of(STA_INFO_EXPECTED_THROUGHPUT).map(|kbit| f64::from(kbit) / 1000.0);
    st.beacon_rx = u64_of(STA_INFO_BEACON_RX);
    st.rx_drop_misc = u64_of(STA_INFO_RX_DROP_MISC);
    st.chain_signal_dbm = find(info, STA_INFO_CHAIN_SIGNAL).and_then(|a| chain_signals(&a));
    st.inactive_ms = u32_of(STA_INFO_INACTIVE_TIME);
    st.fcs_errors = u32_of(STA_INFO_FCS_ERROR_COUNT);
}

/// One u8 dBm per chain, by position: the chains that the driver reports, in the order of their
/// index. The position is not the chain index when the driver skips a chain (chains 0 and 2 are the
/// values 0 and 1). The index is not kept, because the stored list has no place for a gap, and the
/// imbalance check compares the values with each other only. `None` for an empty list or a bad
/// entry: a list without the bad chain would look like a radio with fewer chains.
pub(super) fn chain_signals(a: &Attr<'_>) -> Option<Vec<i32>> {
    let chains: Vec<i32> = a.nested().ok()?.iter().take(limits::MAX_CHAINS).map(|c| c.i8().map(i32::from)).collect::<Option<_>>()?;
    (!chains.is_empty()).then_some(chains)
}

/// The rate fields of a nested `nl80211_rate_info`. A rate has one MCS family; the newest present wins.
pub(super) fn rate_of(r: &[Attr<'_>]) -> Rate {
    let u8_of = |k| find(r, k).and_then(|a| a.u8());
    let family = [(RATE_INFO_EHT_MCS, RATE_INFO_EHT_NSS), (RATE_INFO_HE_MCS, RATE_INFO_HE_NSS), (RATE_INFO_VHT_MCS, RATE_INFO_VHT_NSS)]
        .into_iter()
        .find(|&(mcs, _)| find(r, mcs).is_some());
    let (mcs, nss) = match family {
        Some((m, n)) => (u8_of(m), u8_of(n)),
        None => ht_mcs_nss(u8_of(RATE_INFO_MCS)),
    };
    Rate { mcs, nss, width_mhz: mcs.map(|_| width_mhz(r)) }
}

/// HT index 0-31 is MCS `idx % 8` on `idx / 8 + 1` streams, so MCS compares at the same NSS.
fn ht_mcs_nss(idx: Option<u8>) -> (Option<u8>, Option<u8>) {
    match idx {
        Some(i) if i <= limits::HT_MAX_EQUAL_MODULATION_IDX => {
            (Some(i % limits::HT_MCS_PER_STREAM), Some(i / limits::HT_MCS_PER_STREAM + 1))
        }
        _ => (None, None),
    }
}

/// Width in MHz from the width flags of the rate itself (80+80 counts 160). The widest wins.
fn width_mhz(r: &[Attr<'_>]) -> u16 {
    let has = |k| find(r, k).is_some();
    if has(RATE_INFO_320_MHZ_WIDTH) {
        320
    } else if has(RATE_INFO_160_MHZ_WIDTH) || has(RATE_INFO_80P80_MHZ_WIDTH) {
        160
    } else if has(RATE_INFO_80_MHZ_WIDTH) {
        80
    } else if has(RATE_INFO_40_MHZ_WIDTH) {
        40
    } else {
        limits::DEFAULT_RATE_WIDTH_MHZ
    }
}
