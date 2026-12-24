//! Roam, reconnect and channel change of a Wi-Fi interface, from two sources: the MLME listener
//! (at once) and the station poll (every `wifi_s`, the fallback).
//!
//! Both sources compare with one last known station and update it, so a change gives one event:
//! the source that sees it first reports it, and the other then sees no change. The caller keeps
//! the known station where both sources reach it, and calls these under one lock. The caller marks
//! an event of the poll with the time of the last poll (`EventKind::seen_by_poll`): the change came
//! between the two polls. An event of the listener has its exact time.
//!
//! A roam changes the channel with the AP: that is part of the roam, not a channel change. The
//! poll reports no channel change with a roam, and a roam of the listener forgets the known
//! channel (the event has none), so the next poll does not report the new AP's channel either.

use super::MlmeEvent;
use crate::model::{EventKind, WifiStation};

/// The events of a station poll `st` of `iface`, against the last known station `known`. A roam
/// is another AP; a reconnect is the same AP with a younger connection (it re-associated between
/// two polls). Both need a connection at the last known state and now. A channel change needs the
/// same AP and a known last channel.
pub fn poll_changes(iface: &str, known: Option<&WifiStation>, st: &WifiStation) -> Vec<EventKind> {
    let Some(p) = known.filter(|p| p.connected && st.connected) else { return Vec::new() };
    let mut out = Vec::new();
    if p.bssid != st.bssid {
        out.push(EventKind::Roam { iface: iface.to_string(), from_bssid: p.bssid.clone(), to_bssid: st.bssid.clone(), not_before: None });
    } else if let (Some(a), Some(b)) = (p.connected_s, st.connected_s)
        && b < a
    {
        out.push(EventKind::Reconnect { iface: iface.to_string(), bssid: st.bssid.clone(), not_before: None });
    }
    if p.bssid == st.bssid && p.freq_mhz.is_some() && p.freq_mhz != st.freq_mhz {
        out.push(EventKind::ChannelChange { iface: iface.to_string(), from_mhz: p.freq_mhz, to_mhz: st.freq_mhz, not_before: None });
    }
    out
}

/// The event of an MLME association or channel switch of `iface`, and the update of the last
/// known station `known`. The same rule as [`poll_changes`]: an association with another AP is a
/// roam, with the same AP a reconnect, both only while the known station is connected. Without a
/// known station (no poll yet) there is nothing to compare: no event. A roam forgets the known
/// channel (see the module doc). A disconnect changes nothing here (it has its own event).
/// An association without the AP address (an MLO connect of Wi-Fi 7 has no `NL80211_ATTR_MAC`)
/// cannot tell a roam from a reconnect: it changes nothing, and the next poll compares the AP.
pub fn mlme_change(iface: &str, known: Option<&mut WifiStation>, ev: &MlmeEvent) -> Option<EventKind> {
    let k = known?;
    match ev {
        MlmeEvent::Associated { bssid: None, .. } => None,
        MlmeEvent::Associated { bssid, .. } => {
            let was = k.connected.then(|| k.bssid.clone());
            (k.connected, k.bssid, k.connected_s) = (true, bssid.clone(), Some(0));
            match was? {
                from if from != *bssid => {
                    k.freq_mhz = None;
                    Some(EventKind::Roam { iface: iface.to_string(), from_bssid: from, to_bssid: bssid.clone(), not_before: None })
                }
                _ => Some(EventKind::Reconnect { iface: iface.to_string(), bssid: bssid.clone(), not_before: None }),
            }
        }
        MlmeEvent::ChannelSwitch { freq_mhz, .. } => {
            let from = k.freq_mhz.replace(*freq_mhz);
            (from != Some(*freq_mhz)).then(|| EventKind::ChannelChange {
                iface: iface.to_string(),
                from_mhz: from,
                to_mhz: Some(*freq_mhz),
                not_before: None,
            })
        }
        // No change of the association.
        MlmeEvent::Disconnect { .. } | MlmeEvent::Notice { .. } | MlmeEvent::Lost => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(bssid: &str, connected_s: u32, freq: u32) -> WifiStation {
        WifiStation {
            iface: "wlo1".into(),
            connected: true,
            bssid: Some(bssid.into()),
            freq_mhz: Some(freq),
            connected_s: Some(connected_s),
            ..WifiStation::default()
        }
    }

    fn assoc(bssid: &str) -> MlmeEvent {
        MlmeEvent::Associated { ifindex: 3, bssid: Some(bssid.into()), roam: true }
    }

    fn kinds(evs: &[EventKind]) -> Vec<&'static str> {
        evs.iter()
            .map(|e| match e {
                EventKind::Roam { .. } => "roam",
                EventKind::Reconnect { .. } => "reconnect",
                EventKind::ChannelChange { .. } => "channel",
                _ => "other",
            })
            .collect()
    }

    /// One shared known station, as the run keeps it: each source compares with it and updates it.
    struct Known(Option<WifiStation>);

    impl Known {
        fn poll(&mut self, st: WifiStation) -> Vec<&'static str> {
            let evs = poll_changes("wlo1", self.0.as_ref(), &st);
            self.0 = Some(st);
            kinds(&evs)
        }
        fn mlme(&mut self, ev: MlmeEvent) -> Vec<&'static str> {
            kinds(&mlme_change("wlo1", self.0.as_mut(), &ev).into_iter().collect::<Vec<_>>())
        }
    }

    #[test]
    fn a_roam_seen_by_the_listener_is_not_reported_again_by_the_poll() {
        let mut k = Known(None);
        assert!(k.poll(station("aa", 100, 5180)).is_empty(), "the first poll has nothing to compare");
        assert_eq!(k.mlme(assoc("bb")), ["roam"], "the listener reports the roam at once");
        assert!(k.poll(station("bb", 19, 5180)).is_empty(), "the next poll sees the same AP and a younger link than 0 s: no event");
        assert_eq!(k.mlme(assoc("bb")), ["reconnect"], "the same AP again");
    }

    #[test]
    fn a_roam_seen_by_the_poll_first_is_not_reported_again_by_the_listener() {
        let mut k = Known(None);
        k.poll(station("aa", 100, 5180));
        assert_eq!(k.poll(station("bb", 5, 5500)), ["roam"], "the new AP's channel is part of the roam");
        let Some(EventKind::Roam { from_bssid, to_bssid, .. }) =
            poll_changes("wlo1", Some(&station("aa", 1, 1)), &station("bb", 1, 1)).pop()
        else {
            panic!("a roam")
        };
        assert_eq!((from_bssid.as_deref(), to_bssid.as_deref()), (Some("aa"), Some("bb")));
        assert_eq!(k.mlme(MlmeEvent::ChannelSwitch { ifindex: 3, freq_mhz: 5500 }), Vec::<&str>::new(), "the poll saw this channel");
        assert_eq!(k.mlme(MlmeEvent::ChannelSwitch { ifindex: 3, freq_mhz: 5260 }), ["channel"]);
        assert!(k.poll(station("bb", 30, 5260)).is_empty(), "the listener saw this channel");
    }

    /// Review 0286 M1: two APs on different channels. After a roam, the new AP's channel is no
    /// channel change (a poll channel change near an outage made the AP side the cause).
    #[test]
    fn a_roam_to_an_ap_on_another_channel_is_no_channel_change() {
        let mut k = Known(None);
        k.poll(station("aa", 100, 5180));
        assert_eq!(k.mlme(assoc("bb")), ["roam"]);
        assert!(k.poll(station("bb", 9, 5500)).is_empty(), "the poll after a listener roam: bb is on 5500 MHz");
        assert_eq!(k.poll(station("bb", 39, 5260)), ["channel"], "a later change on the same AP is a channel change");
        assert_eq!(k.poll(station("aa", 2, 5180)), ["roam"], "a roam seen by the poll: no channel change");
    }

    /// Task 0286 follow-up S3: an MLO connect has no AP address. It is no roam to "no AP", and
    /// the known AP stays, so the poll still reports the roam (by its poll window).
    #[test]
    fn an_association_without_an_ap_address_changes_nothing() {
        let mut k = Known(None);
        k.poll(station("aa", 100, 5180));
        let mlo = MlmeEvent::Associated { ifindex: 3, bssid: None, roam: true };
        assert!(k.mlme(mlo.clone()).is_empty(), "no roam from aa to an unknown AP");
        assert_eq!(k.0.as_ref().and_then(|s| s.bssid.as_deref()), Some("aa"), "the known AP stays");
        assert_eq!(k.poll(station("bb", 4, 6115)), ["roam"], "the poll sees the new AP");
        assert!(k.mlme(mlo).is_empty());
        assert_eq!(k.poll(station("bb", 2, 6115)), ["reconnect"], "the poll sees a younger link to the same AP");
    }

    #[test]
    fn no_known_station_or_no_connection_gives_no_event() {
        assert_eq!(Known(None).mlme(assoc("bb")), Vec::<&str>::new(), "no poll yet");
        let mut k = Known(Some(WifiStation { connected: false, ..station("aa", 0, 5180) }));
        assert!(k.mlme(assoc("bb")).is_empty(), "the poll saw no connection: the connect is no roam");
        assert!(k.poll(station("bb", 3, 5180)).is_empty(), "the listener stored the new AP");
        assert_eq!(k.poll(station("bb", 1, 5180)), ["reconnect"], "a younger connection to the same AP");
    }
}
