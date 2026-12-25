//! More facts of the GET_STATION reply that linkwatch asks for (task 0685): frames, bytes and airtime, the
//! received rate, the average signal per antenna, of the acknowledgements and of the beacons, the flags of the
//! connection, and the counts per priority class.
//!
//! No request is new: the kernel sends these attributes today. The rule of `rate_info` applies: an absent or bad
//! attribute costs its own field only. What the kernel sends (`net/wireless/nl80211.c` and
//! `net/mac80211/sta_info.c` of Linux 6.8): an attribute is there only when the driver or `mac80211` fills it.
//! `mac80211` fills some with 0 when the driver has no value. Such a 0 is "not given" here: airtime, the DTIM period
//! and an average signal. A driver without `mac80211` (`brcmfmac`) fills few.

use super::netlink::{Attr, find};
use super::nl80211::*;
use super::rate_info::{Rate, chain_signals, rate_of};
use crate::model::{TxClassCounts, WifiStation};

/// Traffic numbers (TID) of each class: the user priorities of IEEE 802.1D as the kernel maps them (`ieee802_1d_to_ac`).
const BE_TIDS: [u16; 2] = [0, 3];
const BK_TIDS: [u16; 2] = [1, 2];
const VI_TIDS: [u16; 2] = [4, 5];
const VO_TIDS: [u16; 2] = [6, 7];
/// The rest: 8 to 15 have no class, 16 is the entry for frames without a TID (`IEEE80211_NUM_TIDS`).
const OTHER_TIDS: [u16; 9] = [8, 9, 10, 11, 12, 13, 14, 15, 16];

/// The frame count can be this many times the sum of the classes; above it the class counts are not the frames sent.
/// With transmit encapsulation offload (`mt7921`, `ath11k`) the kernel counts a data frame in TX_PACKETS and in no
/// class (`ieee80211_8023_xmit`), and the factor grows with the traffic. In a good answer only control and QoS null
/// frames are outside the classes: power save of the kernel sends two null frames around a burst, so 3 is possible.
const MAX_FRAMES_PER_CLASS_FRAME: u64 = 4;

/// Below this frame count the classes prove nothing. With the same offload some frames at the start of an association
/// have a class: management frames, the frames before the keys, and the data while a block acknowledgement session
/// starts (`ieee80211_8023_xmit` then uses the slow path). Their sum passes the rule above while the offloaded frames
/// are few, and a class would show a false 0. The minimum must be more than `MAX_FRAMES_PER_CLASS_FRAME` times that sum:
/// 1024 is right for a sum up to 255. The paths are from the source of Linux 6.8. The 255 is an estimate, not a
/// measurement: about 10 frames for the connection, and two session starts of 10 ms at 100 Mbit/s with 80 frames each.
/// Accepted limit: when one answer of the access point is lost, a session start takes 1 s (`ADDBA_RESP_INTERVAL`). From
/// about 250 frames per second the sum then passes 255, and lines with too low counts are stored until `tx_packets` is
/// 4 times the sum. No fixed minimum removes this, because the sum grows with the traffic.
/// The counters are cumulative in one association: its first line with counts has the earlier frames too. An
/// association that ends before 1024 frames has no class counts.
const MIN_FRAMES_TO_JUDGE_CLASSES: u64 = 1024;

/// Sets the fields of task 0685 in `st` from the STA_INFO attributes `info`.
pub(super) fn apply(info: &[Attr<'_>], st: &mut WifiStation) {
    let u32_of = |k| find(info, k).and_then(|a| a.u32());
    let u64_of = |k| find(info, k).and_then(|a| a.u64());
    (st.tx_packets, st.rx_packets) = (u32_of(STA_INFO_TX_PACKETS), u32_of(STA_INFO_RX_PACKETS));
    (st.tx_bytes, st.rx_bytes) = (u64_of(STA_INFO_TX_BYTES64), u64_of(STA_INFO_RX_BYTES64));
    // An association has frames in both directions, so a true airtime is never 0.
    let airtime = |k| u64_of(k).filter(|&us| us > 0);
    (st.tx_airtime_us, st.rx_airtime_us) = (airtime(STA_INFO_TX_DURATION), airtime(STA_INFO_RX_DURATION));
    if let Some(r) = find(info, STA_INFO_RX_BITRATE).and_then(|a| a.nested().ok()) {
        let rate = rx_rate(&r);
        (st.rx_mcs, st.rx_nss, st.rx_rate_width_mhz) = (rate.mcs, rate.nss, rate.width_mhz);
        st.rx_guard_ns = rate.mcs.and_then(|_| guard_ns(&r));
    }
    st.chain_signal_avg_dbm =
        find(info, STA_INFO_CHAIN_SIGNAL_AVG).and_then(|a| chain_signals(&a)).filter(|chains| chains.iter().all(|&dbm| dbm < 0));
    let signal = |k| find(info, k).and_then(|a| a.i8()).filter(|&dbm| dbm < 0).map(i32::from);
    st.ack_signal_avg_dbm = signal(STA_INFO_ACK_SIGNAL_AVG);
    st.beacon_signal_avg_dbm = signal(STA_INFO_BEACON_SIGNAL_AVG);
    let flag = |bit| find(info, STA_INFO_STA_FLAGS).and_then(|a| sta_flag(&a, bit));
    (st.wmm, st.mfp) = (flag(STA_FLAG_WME), flag(STA_FLAG_MFP));
    (st.short_slot, st.dtim_period) = find(info, STA_INFO_BSS_PARAM).map(|a| bss_param(&a)).unwrap_or_default();
    if let Some(tids) =
        find(info, STA_INFO_TID_STATS).and_then(|a| tid_stats(&a)).filter(|tids| classes_have_the_frames(tids, st.tx_packets))
    {
        st.tx_class_frames = class_counts(&tids, TID_STATS_TX_MSDU);
        st.tx_class_retries = class_counts(&tids, TID_STATS_TX_MSDU_RETRIES);
        st.tx_class_failed = class_counts(&tids, TID_STATS_TX_MSDU_FAILED);
    }
}

/// The received rate. The access point can send to several stations at once, each in a part of the channel: the
/// kernel then gives no width flag, and "no flag" is not 20 MHz.
fn rx_rate(r: &[Attr<'_>]) -> Rate {
    let other_width = [RATE_INFO_HE_RU_ALLOC, RATE_INFO_EHT_RU_ALLOC, RATE_INFO_5_MHZ_WIDTH, RATE_INFO_10_MHZ_WIDTH];
    let rate = rate_of(r);
    Rate { width_mhz: rate.width_mhz.filter(|_| other_width.iter().all(|&k| find(r, k).is_none())), ..rate }
}

/// The guard interval of a rate with an MCS. HE and EHT have a code. HT and VHT have a flag for the short one.
fn guard_ns(r: &[Attr<'_>]) -> Option<u16> {
    let has = |k| find(r, k).is_some();
    let coded = |k| match find(r, k)?.u8()? {
        0 => Some(800),
        1 => Some(1600),
        2 => Some(3200),
        _ => None,
    };
    if has(RATE_INFO_EHT_MCS) {
        coded(RATE_INFO_EHT_GI)
    } else if has(RATE_INFO_HE_MCS) {
        coded(RATE_INFO_HE_GI)
    } else {
        Some(if has(RATE_INFO_SHORT_GI) { 400 } else { 800 })
    }
}

/// A flag of `nl80211_sta_flag_update`. A flag that is not in the mask is not known, whatever `set` says.
fn sta_flag(a: &Attr<'_>, bit: u32) -> Option<bool> {
    let mask = a.u32()?;
    let set = u32::from_ne_bytes(a.data.get(4..8)?.try_into().ok()?);
    (mask & (1 << bit) != 0).then_some(set & (1 << bit) != 0)
}

/// Short slot time and DTIM period. The kernel sends a flag only when it is set, so "off" needs a nest that has
/// something in it.
fn bss_param(a: &Attr<'_>) -> (Option<bool>, Option<u8>) {
    let Some(p) = a.nested().ok().filter(|p| !p.is_empty()) else { return (None, None) };
    let dtim = find(&p, STA_BSS_PARAM_DTIM_PERIOD).and_then(|a| a.u8()).filter(|&n| n > 0);
    (Some(find(&p, STA_BSS_PARAM_SHORT_SLOT_TIME).is_some()), dtim)
}

/// The entries of TID_STATS: the TID and its counters. An entry with a bad nest has no counters.
fn tid_stats<'a>(a: &Attr<'a>) -> Option<Vec<(u16, Vec<Attr<'a>>)>> {
    let entries = a.nested().ok()?;
    Some(entries.iter().filter_map(|e| Some((e.kind.checked_sub(1)?, e.nested().unwrap_or_default()))).collect())
}

/// Whether the classes have the frames that the station sent. The sum can be larger than `tx_packets`: the kernel counts
/// each segment of a large packet in the class, and `tx_packets` wraps at 32 bits. A part that is missing makes the sum
/// too low, never too high. Without `tx_packets` nothing can show the offload, so the classes are not known: a false 0 is
/// worse than an absent value. `mac80211` always gives both. A good driver loses the classes for a moment after the wrap.
fn classes_have_the_frames(tids: &[(u16, Vec<Attr<'_>>)], tx_packets: Option<u32>) -> bool {
    let sum = tids.iter().filter_map(|(_, counts)| find(counts, TID_STATS_TX_MSDU)?.u64()).fold(0, u64::saturating_add);
    tx_packets.map(u64::from).is_some_and(|n| n >= MIN_FRAMES_TO_JUDGE_CLASSES && n <= sum.saturating_mul(MAX_FRAMES_PER_CLASS_FRAME))
}

/// The sums of the counter `kind` per class. `None` when no class has it.
fn class_counts(tids: &[(u16, Vec<Attr<'_>>)], kind: u16) -> Option<TxClassCounts> {
    let one = |tid: u16| find(&tids.iter().find(|(t, _)| *t == tid)?.1, kind)?.u64();
    // One missing part makes the sum of the class unknown.
    let sum = |class: &[u16]| class.iter().try_fold(0u64, |n, &tid| n.checked_add(one(tid)?));
    let counts = TxClassCounts { be: sum(&BE_TIDS), bk: sum(&BK_TIDS), vi: sum(&VI_TIDS), vo: sum(&VO_TIDS), other: sum(&OTHER_TIDS) };
    (counts != TxClassCounts::default()).then_some(counts)
}
