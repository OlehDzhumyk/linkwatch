//! The event `radio_notice` (task 0649): a notice of the kernel about the radio link of one Wi-Fi path.
//!
//! Each notice is a symptom of the link between the adapter of this host and the access point. It names no
//! guilty side: a weak place, an adapter that sleeps, a driver fault and an access point that is off give the
//! same notice. No address is stored. Spec: docs/design/platform-maximum.md 3.1, L1.

use super::{EventKind, ReaderName, ReaderState, RtnlChange};
use serde::{Deserialize, Serialize};

/// What the kernel said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RadioNotice {
    /// The adapter of this host did not hear the expected beacons of the access point. It does not prove that the
    /// access point stopped: power save, a weak signal and a driver fault of this host give it too.
    BeaconLoss,
    /// Frames of this host in sequence got no acknowledgement on the radio. It does not prove that the other side
    /// did not hear them: a lost acknowledgement looks the same. The other side is usually the access point; with
    /// a direct link (TDLS) it is another device.
    PacketLoss,
    /// Notices before this time are or can be missing: the kernel dropped them, linkwatch could not read them, the
    /// listener was opened again (an adapter came back), or they were over the rate bound.
    Gap,
    /// A notice of a newer version.
    #[serde(other)]
    Other,
}

/// One notice, or a mark of missing ones. Bounded for each path and kind: a burst of 10, then one in 10 s.
/// A session without this event does not say that the link was good: ask [`radio_notice_support`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RadioNoticeEvent {
    pub notice: RadioNotice,
    /// The path. Absent: a `gap` of the listener, which can concern each Wi-Fi path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    /// `packet_loss` only: count of the frames in sequence without an acknowledgement, as the driver or the kernel
    /// gave it. Absent: another notice, or a notice without a count that can be read. It never means 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packets: Option<u32>,
    /// `gap` only: the kind of the notices that the rate bound left out. `gap` here: more marks of the listener.
    /// Absent: the kind is not known, or this is no `gap`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<RadioNotice>,
    /// `gap` only: count of the notices that the rate bound left out. Absent: the count is not known (the kernel
    /// dropped them, or they could not be read), or this is no `gap`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
}

impl RadioNoticeEvent {
    /// A notice with no other fact.
    pub fn new(notice: RadioNotice, iface: Option<&str>) -> Self {
        Self { notice, iface: iface.map(str::to_string), packets: None, of: None, lost: None }
    }
}

/// What a session without a notice of one kind means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioNoticeSupport {
    /// The source was not open, or an older version wrote the session.
    NotRead,
    /// The source is open, and this driver sent no notice of this kind yet. Many drivers never send it: this is
    /// "not known if the driver sends it", never "no loss".
    NotKnown,
    /// The driver sent this kind at least one time.
    Sends,
}

/// Whether the driver of `iface` sends `notice`, from the events of a session, oldest first.
///
/// A `start` event ends the knowledge, because the adapter can be another one. A new kernel interface under the
/// name (`link_added`: a new adapter or a driver start) ends what is known about the driver.
pub fn radio_notice_support<'a>(events: impl IntoIterator<Item = &'a EventKind>, notice: RadioNotice, iface: &str) -> RadioNoticeSupport {
    let mut known = RadioNoticeSupport::NotRead;
    for ev in events {
        match ev {
            EventKind::Start { .. } => known = RadioNoticeSupport::NotRead,
            EventKind::ReaderState(e) if e.reader == ReaderName::WifiNotices && e.iface.as_deref() == Some(iface) => {
                known = match e.state {
                    ReaderState::On if known == RadioNoticeSupport::Sends => known,
                    ReaderState::On => RadioNoticeSupport::NotKnown,
                    ReaderState::Off | ReaderState::NotHere | ReaderState::Failed | ReaderState::Other => RadioNoticeSupport::NotRead,
                }
            }
            EventKind::Rtnl(r)
                if r.change == RtnlChange::LinkAdded && r.iface.as_deref() == Some(iface) && known == RadioNoticeSupport::Sends =>
            {
                known = RadioNoticeSupport::NotKnown;
            }
            // A notice also proves that the source is open: its reader state can come later (its bound).
            EventKind::RadioNotice(n) if n.iface.as_deref() == Some(iface) && (n.notice == notice || n.of == Some(notice)) => {
                known = RadioNoticeSupport::Sends;
            }
            _ => {}
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> EventKind {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn an_absent_value_takes_no_byte_and_a_newer_notice_reads_as_other() {
        let line = r#"{"kind":"radio_notice","notice":"packet_loss","iface":"wlo1","packets":50}"#;
        let EventKind::RadioNotice(e) = read(line) else { panic!("{line}") };
        assert_eq!((e.notice, e.packets, e.of, e.lost), (RadioNotice::PacketLoss, Some(50), None, None));
        assert_eq!(serde_json::to_string(&EventKind::RadioNotice(e)).unwrap(), line);
        let EventKind::RadioNotice(e) = read(r#"{"kind":"radio_notice","notice":"radar","new_field":1}"#) else { panic!() };
        assert_eq!(e, RadioNoticeEvent::new(RadioNotice::Other, None));
    }

    /// The rejected result: a session with a driver that never sent a notice reads as "no beacon loss".
    #[test]
    fn no_notice_is_not_known_or_not_read_and_never_no_loss() {
        use RadioNoticeSupport::{NotKnown, NotRead, Sends};
        let start = r#"{"kind":"start","version":"1","boot_id":"b"}"#;
        let on = r#"{"kind":"reader_state","reader":"wifi_notices","iface":"wlo1","state":"on"}"#;
        let on_other_path = r#"{"kind":"reader_state","reader":"wifi_notices","iface":"wlx9","state":"on"}"#;
        let station_on = r#"{"kind":"reader_state","reader":"wifi_station","iface":"wlo1","state":"on"}"#;
        let failed = r#"{"kind":"reader_state","reader":"wifi_notices","iface":"wlo1","state":"failed","why":"no_answer"}"#;
        let beacon = r#"{"kind":"radio_notice","notice":"beacon_loss","iface":"wlo1"}"#;
        let packets = r#"{"kind":"radio_notice","notice":"packet_loss","iface":"wlo1","packets":50}"#;
        let beacon_of_other_path = r#"{"kind":"radio_notice","notice":"beacon_loss","iface":"wlx9"}"#;
        let left_out = r#"{"kind":"radio_notice","notice":"gap","iface":"wlo1","of":"beacon_loss","lost":3}"#;
        let overrun = r#"{"kind":"radio_notice","notice":"gap"}"#;
        let replug = r#"{"kind":"rtnl","change":"link_added","iface":"wlo1"}"#;
        let rows: [(&[&str], RadioNoticeSupport); 14] = [
            (&[], NotRead),
            (&[start], NotRead),
            (&[start, on_other_path, station_on, beacon_of_other_path], NotRead),
            (&[start, on], NotKnown),
            (&[start, on, packets, overrun], NotKnown),
            (&[start, on, beacon], Sends),
            (&[start, beacon], Sends),
            (&[start, on, left_out], Sends),
            (&[start, beacon, on], Sends),
            (&[start, on, beacon, failed], NotRead),
            (&[start, on, beacon, failed, on], NotKnown),
            (&[start, on, beacon, replug], NotKnown),
            (&[start, replug], NotRead),
            (&[start, on, beacon, start], NotRead),
        ];
        for (i, (lines, want)) in rows.into_iter().enumerate() {
            let events: Vec<_> = lines.iter().map(|l| read(l)).collect();
            assert_eq!(radio_notice_support(&events, RadioNotice::BeaconLoss, "wlo1"), want, "row {i}");
        }
    }
}
