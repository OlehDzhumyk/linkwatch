//! Wi-Fi statistics over nl80211 (generic netlink), hand-written.
//!
//! [`Nl80211`] owns one blocking netlink socket with a receive and send
//! timeout ([`NL_TIMEOUT`]), so no call can hang. The methods block for up to
//! that time: call them from `tokio::task::spawn_blocking` (the struct is
//! `Send`). Reading station, survey and cached scan results works
//! unprivileged; [`Nl80211::start_scan`] needs CAP_NET_ADMIN.

mod akm;
mod family;
mod ies;
mod mlme;
pub mod netlink;
pub mod nl80211;
mod notices;
mod radio_facts;
mod rate_info;
mod scan_listen;
mod station;

pub use mlme::{MlmeEvent, Nl80211Events};
pub use notices::{NoticeBound, limits as notice_limits};
pub use scan_listen::{ScanEdge, ScanEvent, ScanListener, ScanTracker, limits as scan_limits};
pub use station::{mlme_change, poll_changes};

use crate::model::{ChannelLoad, ScanBss, SurveyEntry, WifiStation, freq_to_channel};
use anyhow::{Context, Result, bail};
use ies::{ParsedIes, classify_security, parse_ies};
use netlink::{Attr, GENL_HDRLEN, GenlSocket, MsgBuilder, NLM_F_ACK, NLM_F_DUMP, NLM_F_REQUEST, errno, find, parse_attrs};
use nl80211::*;
use std::time::Duration;

/// Receive/send timeout of the netlink socket.
pub const NL_TIMEOUT: Duration = Duration::from_secs(2);

/// An open nl80211 session.
#[derive(Debug)]
pub struct Nl80211 {
    sock: GenlSocket,
    /// The name of the family: "nl80211", another one only in a test.
    name: &'static str,
    family: u16,
}

/// What GET_INTERFACE tells about the current channel.
#[derive(Debug, Default, PartialEq)]
struct IfaceInfo {
    ssid: Option<String>,
    freq_mhz: Option<u32>,
    width_mhz: Option<u32>,
}

impl Nl80211 {
    /// Opens a netlink socket and resolves the "nl80211" family.
    pub fn open() -> Result<Self> {
        let (mut sock, name) = (GenlSocket::open(NL_TIMEOUT)?, "nl80211");
        let family = sock.family_id(name).context("nl80211 is not available (no Wi-Fi driver loaded?)")?;
        Ok(Self { sock, name, family })
    }

    fn request(&mut self, cmd: u8, iface: &str, dump: bool) -> Result<Vec<Vec<u8>>> {
        let ifindex = ifindex(iface)?;
        let flags = NLM_F_REQUEST | if dump { NLM_F_DUMP } else { NLM_F_ACK };
        self.send(flags, cmd, |b| b.attr_u32(ATTR_IFINDEX, ifindex))
    }

    /// Sends one request; `attrs` adds its attributes. It works also after a reload of the module ([`family`]).
    fn send(&mut self, flags: u16, cmd: u8, attrs: impl Fn(MsgBuilder) -> MsgBuilder) -> Result<Vec<Vec<u8>>> {
        let send = |sock: &mut GenlSocket, id: u16| {
            let seq = sock.next_seq();
            sock.request(&attrs(MsgBuilder::new(id, flags, seq, cmd, 0)).finish(), seq)
        };
        family::with_family(&mut self.sock, &mut self.family, send, |sock| sock.family_id(self.name))
    }

    /// Station statistics of the AP we are associated with.
    /// `connected = false` (and no other fields) when not associated.
    pub fn station(&mut self, iface: &str) -> Result<WifiStation> {
        let mut st = WifiStation { iface: iface.to_string(), ..Default::default() };
        let stations = self.request(CMD_GET_STATION, iface, true).context("GET_STATION")?;
        let Some(p) = stations.first() else {
            return Ok(st);
        };
        parse_station(genl_payload(p), &mut st)?;
        if !st.connected {
            return Ok(st);
        }
        let info = self
            .request(CMD_GET_INTERFACE, iface, false)
            .context("GET_INTERFACE")?
            .first()
            .map(|p| parse_interface(genl_payload(p)))
            .transpose()?
            .unwrap_or_default();
        st.freq_mhz = info.freq_mhz;
        st.channel = info.freq_mhz.and_then(freq_to_channel);
        st.width_mhz = info.width_mhz;
        st.ssid = info.ssid;
        if st.ssid.is_none() {
            // Older kernels do not report the SSID in GET_INTERFACE: take it
            // from the associated BSS in the scan cache.
            if let Ok(bss) = self.scan_results(iface) {
                st.ssid = bss.into_iter().find(|b| b.associated).and_then(|b| b.ssid);
            }
        }
        st.power_save = self.power_save(iface).ok().flatten();
        Ok(st)
    }

    /// Reads whether client Wi-Fi power-save is enabled (`CMD_GET_POWER_SAVE`).
    pub fn power_save(&mut self, iface: &str) -> Result<Option<bool>> {
        let msgs = self.request(CMD_GET_POWER_SAVE, iface, false).context("GET_POWER_SAVE")?;
        let Some(p) = msgs.first() else {
            return Ok(None);
        };
        parse_power_save(genl_payload(p))
    }

    /// Regulatory country of the radio behind `iface` (`"00"` is the restrictive world domain).
    /// Self-managed drivers (iwlwifi LAR) have their own domain, so the wiphy is asked first.
    pub fn reg_alpha2(&mut self, iface: &str) -> Result<Option<String>> {
        let wiphy = self
            .request(CMD_GET_INTERFACE, iface, false)
            .context("GET_INTERFACE")?
            .first()
            .and_then(|p| parse_attrs(genl_payload(p)).ok().and_then(|a| find(&a, ATTR_WIPHY).and_then(|x| x.u32())));
        let ask = |b: MsgBuilder| if let Some(w) = wiphy { b.attr_u32(ATTR_WIPHY, w) } else { b };
        let msgs = self.send(NLM_F_REQUEST | NLM_F_ACK, CMD_GET_REG, ask).context("GET_REG")?;
        Ok(msgs.first().and_then(|p| parse_reg_alpha2(genl_payload(p))))
    }

    /// How many antennas the radio behind `iface` has. None: the driver does not say it. `iface`
    /// must be a Wi-Fi interface: for another one the kernel answers with every radio.
    pub fn antennas(&mut self, iface: &str) -> Result<Option<u32>> {
        let ifindex = ifindex(iface)?;
        // Split, as `iw` asks: a radio with many channels does not fit in one message.
        let ask = |b: MsgBuilder| b.attr_u32(ATTR_IFINDEX, ifindex).attr(ATTR_SPLIT_WIPHY_DUMP, &[]);
        let msgs = self.send(NLM_F_REQUEST | NLM_F_DUMP, CMD_GET_WIPHY, ask).context("GET_WIPHY")?;
        Ok(msgs.iter().find_map(|p| parse_antennas(genl_payload(p))))
    }

    /// Channel survey of all frequencies the driver reports.
    ///
    /// Some drivers (seen with mt7921) never set the in-use flag. Then the
    /// entry matching the current operating frequency from GET_INTERFACE is
    /// marked `in_use`, so [`channel_load`] still has a channel to follow.
    pub fn survey(&mut self, iface: &str) -> Result<Vec<SurveyEntry>> {
        let msgs = self.request(CMD_GET_SURVEY, iface, true).context("GET_SURVEY")?;
        let mut out = Vec::with_capacity(msgs.len());
        for p in &msgs {
            if let Some(e) = parse_survey(genl_payload(p))? {
                out.push(e);
            }
        }
        if !out.iter().any(|e| e.in_use) {
            let freq = self
                .request(CMD_GET_INTERFACE, iface, false)
                .ok()
                .and_then(|r| r.first().and_then(|p| parse_interface(genl_payload(p)).ok()))
                .and_then(|i| i.freq_mhz);
            mark_in_use(&mut out, freq);
        }
        Ok(out)
    }

    /// Starts an active scan. Results appear later in [`Self::scan_results`]. A scan that is already
    /// running is an error ([`scan_runs_already`]): the kernel then starts no scan of ours.
    pub fn start_scan(&mut self, iface: &str) -> Result<()> {
        match self.request(CMD_TRIGGER_SCAN, iface, false) {
            Ok(_) => Ok(()),
            Err(e) => match errno(&e) {
                Some(libc::EPERM | libc::EACCES) => bail!(
                    "triggering a Wi-Fi scan on {iface} needs CAP_NET_ADMIN \
                     (run as root or grant cap_net_admin); only cached results are available"
                ),
                _ => Err(e.context(format!("TRIGGER_SCAN on {iface}"))),
            },
        }
    }

    /// BSS list from the kernel scan cache.
    pub fn scan_results(&mut self, iface: &str) -> Result<Vec<ScanBss>> {
        let msgs = self.request(CMD_GET_SCAN, iface, true).context("GET_SCAN")?;
        let mut out = Vec::with_capacity(msgs.len());
        for p in &msgs {
            if let Some(b) = parse_bss(genl_payload(p))? {
                out.push(b);
            }
        }
        Ok(out)
    }
}

/// An error of [`Nl80211::start_scan`]: a scan, of any program, runs on the interface now.
pub fn scan_runs_already(e: &anyhow::Error) -> bool {
    errno(e) == Some(libc::EBUSY)
}

/// An error of [`Nl80211::start_scan`]: the kernel gave no answer, so the scan can run.
pub fn scan_may_run(e: &anyhow::Error) -> bool {
    e.downcast_ref::<netlink::NoAnswer>().is_some()
}

/// The kernel answered a request, but the answer was cut or corrupt.
pub fn reply_was_bad(e: &anyhow::Error) -> bool {
    e.is::<netlink::BadReply>()
}

pub(crate) fn parse_power_save(attrs_buf: &[u8]) -> Result<Option<bool>> {
    let attrs = parse_attrs(attrs_buf)?;
    Ok(match find(&attrs, ATTR_PS_STATE).and_then(|a| a.u32()) {
        Some(PS_ENABLED) => Some(true),
        Some(PS_DISABLED) => Some(false),
        _ => None,
    })
}

fn ifindex(iface: &str) -> Result<u32> {
    match crate::link::index_of(iface) {
        Some(i) => Ok(i),
        None => bail!("interface {iface} not found"),
    }
}

fn parse_reg_alpha2(attrs: &[u8]) -> Option<String> {
    let a = parse_attrs(attrs).ok()?;
    let s = find(&a, ATTR_REG_ALPHA2)?.string();
    (!s.is_empty()).then_some(s)
}

/// The antennas of a wiphy message: those that can send or receive. None: this message or this
/// driver does not say it (0 is the kernel's "not set").
fn parse_antennas(attrs: &[u8]) -> Option<u32> {
    let a = parse_attrs(attrs).ok()?;
    let mask = |kind| find(&a, kind).and_then(|x| x.u32()).unwrap_or(0);
    let both = mask(ATTR_WIPHY_ANTENNA_AVAIL_TX) | mask(ATTR_WIPHY_ANTENNA_AVAIL_RX);
    (both != 0).then(|| both.count_ones())
}

/// Attribute area of a generic-netlink message payload.
fn genl_payload(p: &[u8]) -> &[u8] {
    p.get(GENL_HDRLEN..).unwrap_or_default()
}

fn mac_string(b: &[u8]) -> Option<String> {
    let b: &[u8; 6] = b.get(..6)?.try_into().ok()?;
    Some(format!("{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", b[0], b[1], b[2], b[3], b[4], b[5]))
}

/// Bitrate in Mbit/s from a nested `nl80211_rate_info`. `None` for a bad nest too: it must not
/// cost the signal and the counters of the station.
fn bitrate_mbps(a: Attr<'_>) -> Option<f64> {
    let r = a.nested().ok()?;
    let v =
        find(&r, RATE_INFO_BITRATE32).and_then(|x| x.u32()).or_else(|| find(&r, RATE_INFO_BITRATE).and_then(|x| x.u16()).map(u32::from));
    v.filter(|&v| v > 0).map(|v| f64::from(v) / 10.0)
}

fn parse_station(attrs_buf: &[u8], st: &mut WifiStation) -> Result<()> {
    let attrs = parse_attrs(attrs_buf)?;
    let Some(info) = find(&attrs, ATTR_STA_INFO) else {
        return Ok(());
    };
    st.connected = true;
    st.bssid = find(&attrs, ATTR_MAC).and_then(|a| mac_string(a.data));
    let info = info.nested()?;
    let u32_of = |k| find(&info, k).and_then(|a| a.u32());
    st.signal_dbm = find(&info, STA_INFO_SIGNAL).and_then(|a| a.i8()).map(i32::from);
    st.signal_avg_dbm = find(&info, STA_INFO_SIGNAL_AVG).and_then(|a| a.i8()).map(i32::from);
    st.tx_bitrate_mbps = find(&info, STA_INFO_TX_BITRATE).and_then(bitrate_mbps);
    st.rx_bitrate_mbps = find(&info, STA_INFO_RX_BITRATE).and_then(bitrate_mbps);
    st.tx_retries = u32_of(STA_INFO_TX_RETRIES);
    st.tx_failed = u32_of(STA_INFO_TX_FAILED);
    st.beacon_loss = u32_of(STA_INFO_BEACON_LOSS);
    st.connected_s = u32_of(STA_INFO_CONNECTED_TIME);
    rate_info::apply_details(&info, st);
    radio_facts::apply(&info, st);
    Ok(())
}

fn ssid_string(raw: &[u8]) -> Option<String> {
    // Hidden networks report an empty or all-zero SSID.
    if raw.is_empty() || raw.iter().all(|&b| b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(raw).into_owned())
}

fn parse_interface(attrs_buf: &[u8]) -> Result<IfaceInfo> {
    let attrs = parse_attrs(attrs_buf)?;
    Ok(IfaceInfo {
        ssid: find(&attrs, ATTR_SSID).and_then(|a| ssid_string(a.data)),
        freq_mhz: find(&attrs, ATTR_WIPHY_FREQ).and_then(|a| a.u32()),
        width_mhz: find(&attrs, ATTR_CHANNEL_WIDTH).and_then(|a| a.u32()).and_then(chan_width_mhz),
    })
}

fn parse_survey(attrs_buf: &[u8]) -> Result<Option<SurveyEntry>> {
    let attrs = parse_attrs(attrs_buf)?;
    let Some(info) = find(&attrs, ATTR_SURVEY_INFO) else {
        return Ok(None);
    };
    let s = info.nested()?;
    let Some(freq) = find(&s, SURVEY_INFO_FREQUENCY).and_then(|a| a.u32()) else {
        return Ok(None);
    };
    let u64_of = |k| find(&s, k).and_then(|a| a.u64());
    Ok(Some(SurveyEntry {
        freq_mhz: freq,
        in_use: find(&s, SURVEY_INFO_IN_USE).is_some(),
        noise_dbm: find(&s, SURVEY_INFO_NOISE).and_then(|a| a.i8()).map(i32::from),
        active_ms: u64_of(SURVEY_INFO_TIME),
        busy_ms: u64_of(SURVEY_INFO_TIME_BUSY),
        rx_ms: u64_of(SURVEY_INFO_TIME_RX),
        tx_ms: u64_of(SURVEY_INFO_TIME_TX),
        ext_busy_ms: u64_of(SURVEY_INFO_TIME_EXT_BUSY),
        bss_rx_ms: u64_of(SURVEY_INFO_TIME_BSS_RX),
        scan_ms: u64_of(SURVEY_INFO_TIME_SCAN),
    }))
}

/// Marks the entry of `freq` as in use when the driver flagged none.
fn mark_in_use(entries: &mut [SurveyEntry], freq: Option<u32>) {
    if entries.iter().any(|e| e.in_use) {
        return;
    }
    if let Some(e) = freq.and_then(|f| entries.iter_mut().find(|e| e.freq_mhz == f)) {
        e.in_use = true;
    }
}

fn parse_bss(attrs_buf: &[u8]) -> Result<Option<ScanBss>> {
    let attrs = parse_attrs(attrs_buf)?;
    let Some(bss) = find(&attrs, ATTR_BSS) else {
        return Ok(None);
    };
    let b = bss.nested()?;
    let (Some(bssid), Some(freq)) = (find(&b, BSS_BSSID).and_then(|a| mac_string(a.data)), find(&b, BSS_FREQUENCY).and_then(|a| a.u32()))
    else {
        return Ok(None);
    };
    let ie = find(&b, BSS_INFORMATION_ELEMENTS).map(|a| parse_ies(a.data)).unwrap_or_default();
    let bcn = find(&b, BSS_BEACON_IES).map(|a| parse_ies(a.data)).unwrap_or_default();
    let width_mhz = match (ie.width_mhz, bcn.width_mhz) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    let merged = ParsedIes {
        ssid: ie.ssid.or(bcn.ssid),
        width_mhz,
        has_rsn: ie.has_rsn || bcn.has_rsn,
        has_wpa1: ie.has_wpa1 || bcn.has_wpa1,
        has_sae: ie.has_sae || bcn.has_sae,
        has_psk: ie.has_psk || bcn.has_psk,
        has_tkip: ie.has_tkip || bcn.has_tkip,
        wps: ie.wps || bcn.wps,
        pmf: ie.pmf.or(bcn.pmf),
        bss_load: ie.bss_load.or(bcn.bss_load),
        akms: ie.akms.and(bcn.akms),
    };
    let cap = find(&b, BSS_CAPABILITY).and_then(|a| a.u16());
    let security = classify_security(&merged, cap);
    Ok(Some(ScanBss {
        bssid,
        ssid: merged.ssid,
        freq_mhz: freq,
        channel: freq_to_channel(freq),
        width_mhz: merged.width_mhz,
        signal_dbm: find(&b, BSS_SIGNAL_MBM).and_then(|a| a.i32()).map(|m| f64::from(m) / 100.0),
        seen_ms_ago: find(&b, BSS_SEEN_MS_AGO).and_then(|a| a.u32()),
        associated: find(&b, BSS_STATUS).and_then(|a| a.u32()) == Some(BSS_STATUS_ASSOCIATED),
        security,
        wps: merged.wps,
        pmf: merged.pmf.map(str::to_string),
        bss_load_stations: merged.bss_load.map(|l| l.stations),
        bss_load_util_255: merged.bss_load.map(|l| l.util_255),
        password: merged.akms.password(cap),
    }))
}

/// Utilisation between two surveys of the same frequency.
/// `None` when the frequency differs, the time or busy counter is missing, a counter went
/// backwards (driver reset), or no time passed. A missing RX or TX counter leaves only that share
/// unknown, and so does a missing or lower counter of the second half or of the own network.
pub fn channel_load(prev: &SurveyEntry, cur: &SurveyEntry, iface: &str) -> Option<ChannelLoad> {
    if prev.freq_mhz != cur.freq_mhz {
        return None;
    }
    fn delta(a: Option<u64>, b: Option<u64>) -> Option<Option<u64>> {
        match (a, b) {
            (Some(a), Some(b)) => b.checked_sub(a).map(Some),
            _ => Some(None),
        }
    }
    let interval = delta(prev.active_ms, cur.active_ms)??;
    let busy = delta(prev.busy_ms, cur.busy_ms)??;
    let rx = delta(prev.rx_ms, cur.rx_ms)?;
    let tx = delta(prev.tx_ms, cur.tx_ms)?;
    // A lower value of these two costs its own share only (task 0685).
    let ext_busy = delta(prev.ext_busy_ms, cur.ext_busy_ms).flatten();
    let bss_rx = delta(prev.bss_rx_ms, cur.bss_rx_ms).flatten();
    if interval == 0 {
        return None;
    }
    let pct = |v: u64| (v as f64 * 100.0 / interval as f64).clamp(0.0, 100.0);
    Some(ChannelLoad {
        iface: iface.to_string(),
        freq_mhz: cur.freq_mhz,
        noise_dbm: cur.noise_dbm,
        busy_pct: pct(busy),
        rx_pct: rx.map(pct),
        tx_pct: tx.map(pct),
        interval_ms: interval,
        ext_busy_pct: ext_busy.map(pct),
        bss_rx_pct: bss_rx.map(pct),
    })
}

#[cfg(test)]
mod rate_info_tests;
#[cfg(test)]
mod tests;
