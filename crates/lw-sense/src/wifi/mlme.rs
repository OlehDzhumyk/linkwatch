//! The nl80211 `mlme` multicast listener: disconnects, channel switches, connects, roams and the notices
//! about the radio link (task 0649), at the time the kernel reports them. It only listens: it never sends
//! `SET_CQM`, which needs administrator rights and changes the adapter for all programs.

use super::*;
use crate::model::RadioNotice;
use crate::rtnl_events::Received;

/// Kernel MLME multicast events received on the nl80211 `mlme` group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlmeEvent {
    Disconnect {
        ifindex: u32,
        bssid: Option<String>,
        reason_code: Option<u16>,
        by_ap: Option<bool>,
        timed_out: bool,
    },
    ChannelSwitch {
        ifindex: u32,
        freq_mhz: u32,
    },
    /// The interface is associated with the AP `bssid`: a successful `CMD_CONNECT`, or a
    /// `CMD_ROAM` (`roam`: the driver moved to another AP itself).
    Associated {
        ifindex: u32,
        bssid: Option<String>,
        roam: bool,
    },
    /// The kernel saw a sign of a bad radio link on the interface ([`RadioNotice::BeaconLoss`] or
    /// [`RadioNotice::PacketLoss`]). The address of the other side in the message is not read.
    Notice {
        ifindex: u32,
        notice: RadioNotice,
        /// `PacketLoss`: frames without an acknowledgement. None: not given, or not readable.
        packets: Option<u32>,
    },
    /// Messages of this group are missing: the kernel dropped them, or a notice did not parse. It can be
    /// a disconnect too.
    Lost,
}

/// Non-blocking-friendly (timeout-bounded) nl80211 `mlme` multicast listener.
#[derive(Debug)]
pub struct Nl80211Events {
    sock: GenlSocket,
    family: u16,
}

impl Nl80211Events {
    pub fn open(timeout: Duration) -> Result<Self> {
        let mut ctrl = GenlSocket::open(NL_TIMEOUT)?;
        let (family, groups) = ctrl.family_info("nl80211").context("nl80211 is not available")?;
        let group = groups.into_iter().find(|(n, _)| n == "mlme");
        let (_, group_id) =
            group.ok_or(std::io::ErrorKind::NotFound).map_err(std::io::Error::from).context("nl80211 multicast group 'mlme'")?;
        let sock = GenlSocket::open_multicast(group_id, timeout)?;
        Ok(Self { sock, family })
    }

    /// Waits up to the socket timeout for one datagram and returns its events. None: nothing arrived.
    pub fn next_events(&mut self) -> Result<Option<Vec<MlmeEvent>>> {
        events_of(self.family, self.sock.recv_datagram()?)
    }
}

/// The events of one receive. Messages that the kernel dropped are [`MlmeEvent::Lost`], not "nothing arrived".
fn events_of(family: u16, got: Received) -> Result<Option<Vec<MlmeEvent>>> {
    let buf = match got {
        Received::Datagram(buf) => buf,
        Received::Idle => return Ok(None),
        Received::Overrun => return Ok(Some(vec![MlmeEvent::Lost])),
    };
    let msgs = netlink::parse_messages(&buf)?;
    Ok(Some(msgs.into_iter().filter_map(|m| parse_mlme_msg(family, m)).collect()))
}

pub(crate) fn parse_mlme_msg(family: u16, msg: netlink::Msg<'_>) -> Option<MlmeEvent> {
    if msg.ty != family {
        return None;
    }
    let cmd = *msg.payload.first()?;
    let attrs = parse_attrs(genl_payload(msg.payload)).ok()?;
    let ifindex = find(&attrs, ATTR_IFINDEX)?.u32()?;
    match cmd {
        CMD_DISCONNECT | CMD_DEAUTHENTICATE | CMD_DISASSOCIATE | CMD_CONN_FAILED => {
            let mut bssid = find(&attrs, ATTR_MAC).and_then(|a| mac_string(a.data));
            let mut reason_code = find(&attrs, ATTR_REASON_CODE).and_then(|a| a.u16());
            let mut by_ap = find(&attrs, ATTR_DISCONNECTED_BY_AP).map(|_| true);
            let timed_out = find(&attrs, ATTR_TIMED_OUT).is_some();
            if let Some(frame) = find(&attrs, ATTR_FRAME).map(|a| a.data)
                && frame.len() >= 26
            {
                if bssid.is_none() {
                    bssid = mac_string(&frame[16..22]);
                }
                if reason_code.is_none() && (frame[0] & 0x0c) == 0 && matches!(frame[0] & 0xf0, 0xa0 | 0xc0) {
                    reason_code = Some(u16::from_le_bytes([frame[24], frame[25]]));
                }
                if by_ap.is_none() {
                    by_ap = Some(frame[10..16] == frame[16..22]);
                }
            }
            Some(MlmeEvent::Disconnect { ifindex, bssid, reason_code, by_ap, timed_out })
        }
        CMD_CH_SWITCH_NOTIFY => {
            let freq_mhz = find(&attrs, ATTR_WIPHY_FREQ)?.u32()?;
            Some(MlmeEvent::ChannelSwitch { ifindex, freq_mhz })
        }
        CMD_CONNECT | CMD_ROAM => associated(cmd, ifindex, &attrs),
        CMD_NOTIFY_CQM => radio_notice(ifindex, &attrs),
        _ => None,
    }
}

/// A notice about the connection quality. The kernel puts one notice in one message. A threshold notice
/// (signal, share of failed frames) is of the program that set the threshold: None. A message without a
/// readable content can be any of them, so it is [`MlmeEvent::Lost`].
fn radio_notice(ifindex: u32, attrs: &[Attr<'_>]) -> Option<MlmeEvent> {
    let Some(Ok(cqm)) = find(attrs, ATTR_CQM).map(|a| a.nested()) else { return Some(MlmeEvent::Lost) };
    if let Some(count) = find(&cqm, CQM_PKT_LOSS_EVENT) {
        return Some(MlmeEvent::Notice { ifindex, notice: RadioNotice::PacketLoss, packets: count.u32() });
    }
    find(&cqm, CQM_BEACON_LOSS_EVENT).map(|_| MlmeEvent::Notice { ifindex, notice: RadioNotice::BeaconLoss, packets: None })
}

/// A connect or a roam. The kernel sends `CMD_CONNECT` also for a failed connect: its status code
/// is not 0 (IEEE 802.11 status code; the kernel always puts it), and it is no association.
/// mac80211 drivers with station management in user space (wpa_supplicant) report a roam as a `CMD_CONNECT`
/// to another AP; drivers that roam themselves send `CMD_ROAM`.
fn associated(cmd: u8, ifindex: u32, attrs: &[Attr<'_>]) -> Option<MlmeEvent> {
    let roam = cmd == CMD_ROAM;
    if !roam && find(attrs, ATTR_STATUS_CODE).and_then(|a| a.u16()) != Some(0) {
        return None;
    }
    let bssid = find(attrs, ATTR_MAC).and_then(|a| mac_string(a.data));
    Some(MlmeEvent::Associated { ifindex, bssid, roam })
}

#[cfg(test)]
mod tests {
    use super::netlink::tests::nla;
    use super::*;

    fn parse(cmd: u8, attrs: &[Vec<u8>]) -> Option<MlmeEvent> {
        let payload = [&[cmd, 0, 0, 0][..], &attrs.concat()].concat();
        parse_mlme_msg(41, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &payload })
    }

    #[test]
    fn fs_b02_mlme_parse() {
        let disc_attrs = [
            nla(ATTR_IFINDEX, &4u32.to_ne_bytes()),
            nla(ATTR_MAC, &[0x02, 0, 0, 0, 0, 1]),
            nla(ATTR_REASON_CODE, &4u16.to_ne_bytes()),
            nla(ATTR_DISCONNECTED_BY_AP, &[]),
        ]
        .concat();
        let disc_payload = [&[CMD_DISCONNECT, 0, 0, 0][..], &disc_attrs].concat();
        let ev = parse_mlme_msg(41, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &disc_payload }).unwrap();
        assert_eq!(
            ev,
            MlmeEvent::Disconnect {
                ifindex: 4,
                bssid: Some("02:00:00:00:00:01".into()),
                reason_code: Some(4),
                by_ap: Some(true),
                timed_out: false,
            }
        );

        // 802.11 Deauth frame (type=0, subtype=0xc => 0xc0): SA == BSSID => by_ap=Some(true), reason=7
        let mut frame = vec![0u8; 26];
        frame[0] = 0xc0;
        frame[10..16].copy_from_slice(&[0x02, 0, 0, 0, 0, 9]);
        frame[16..22].copy_from_slice(&[0x02, 0, 0, 0, 0, 9]);
        frame[24..26].copy_from_slice(&7u16.to_le_bytes());
        let deauth_attrs = [nla(ATTR_IFINDEX, &5u32.to_ne_bytes()), nla(ATTR_FRAME, &frame)].concat();
        let deauth_payload = [&[CMD_DEAUTHENTICATE, 0, 0, 0][..], &deauth_attrs].concat();
        assert_eq!(
            parse_mlme_msg(41, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &deauth_payload }),
            Some(MlmeEvent::Disconnect {
                ifindex: 5,
                bssid: Some("02:00:00:00:00:09".into()),
                reason_code: Some(7),
                by_ap: Some(true),
                timed_out: false,
            })
        );

        let cs_attrs = [nla(ATTR_IFINDEX, &4u32.to_ne_bytes()), nla(ATTR_WIPHY_FREQ, &5260u32.to_ne_bytes())].concat();
        let cs_payload = [&[CMD_CH_SWITCH_NOTIFY, 0, 0, 0][..], &cs_attrs].concat();
        assert_eq!(
            parse_mlme_msg(41, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &cs_payload }),
            Some(MlmeEvent::ChannelSwitch { ifindex: 4, freq_mhz: 5260 })
        );

        // Wrong family or truncated payload must return None, never panic.
        assert_eq!(parse_mlme_msg(99, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &cs_payload }), None);
        assert_eq!(parse_mlme_msg(41, netlink::Msg { ty: 41, flags: 0, seq: 0, payload: &[CMD_DISCONNECT] }), None);
    }

    /// Task 0649 (H3): both notices, with the count of the frames. A value that is absent or cut is no 0.
    #[test]
    fn the_two_notices_of_the_radio_link_are_read() {
        let ifx = nla(ATTR_IFINDEX, &4u32.to_ne_bytes());
        // The address of the access point is in the message. The event has no field for it.
        let mac = nla(ATTR_MAC, &[0x02, 0, 0, 0, 0, 7]);
        let cqm = |inner: &[u8]| parse(CMD_NOTIFY_CQM, &[nla(ATTR_WIPHY, &[0; 4]), ifx.clone(), mac.clone(), nla(ATTR_CQM, inner)]);
        let notice = |notice, packets| Some(MlmeEvent::Notice { ifindex: 4, notice, packets });
        // The numbers of `enum nl80211_attr_cqm`, Linux 6.8: they must not follow a wrong constant.
        assert_eq!(cqm(&nla(8, &[])), notice(RadioNotice::BeaconLoss, None));
        assert_eq!(cqm(&nla(4, &50u32.to_ne_bytes())), notice(RadioNotice::PacketLoss, Some(50)));
        assert_eq!(cqm(&nla(4, &[50, 0])), notice(RadioNotice::PacketLoss, None), "a count that is cut");
        let with_unknown = [nla(77, &[1]), nla(8, &[])].concat();
        assert_eq!(cqm(&with_unknown), notice(RadioNotice::BeaconLoss, None), "an unknown attribute beside it");

        for (kind, what) in [(3, "signal threshold"), (6, "failed frames"), (77, "unknown")] {
            assert_eq!(cqm(&nla(kind, &1u32.to_ne_bytes())), None, "{what}");
        }
        assert_eq!(cqm(&[9, 0, 8, 0]), Some(MlmeEvent::Lost), "a content that does not parse");
        assert_eq!(parse(CMD_NOTIFY_CQM, &[ifx]), Some(MlmeEvent::Lost), "no content");
        assert_eq!(parse(64, &[nla(ATTR_CQM, &nla(8, &[]))]), None, "no interface index");
    }

    /// Review 0649 f4: each kind of receive. An overrun is a loss, and "nothing arrived" is no empty datagram.
    #[test]
    fn an_overrun_is_a_loss_and_an_idle_receive_is_nothing() {
        const FAMILY: u16 = 41;
        let notice = |ty| {
            let b = netlink::MsgBuilder::new(ty, 0, 0, CMD_NOTIFY_CQM, 1);
            b.attr(ATTR_IFINDEX, &4u32.to_ne_bytes()).attr(ATTR_CQM, &nla(CQM_BEACON_LOSS_EVENT, &[])).finish()
        };
        let beacon = MlmeEvent::Notice { ifindex: 4, notice: RadioNotice::BeaconLoss, packets: None };
        let of = |got| events_of(FAMILY, got).unwrap();
        assert_eq!(of(Received::Datagram(notice(FAMILY))), Some(vec![beacon]));
        assert_eq!(of(Received::Datagram(notice(FAMILY + 1))), Some(vec![]), "a message of another family");
        assert_eq!(of(Received::Idle), None);
        assert_eq!(of(Received::Overrun), Some(vec![MlmeEvent::Lost]));
        assert!(events_of(FAMILY, Received::Datagram(vec![1; 20])).is_err(), "a datagram that does not parse");
    }

    #[test]
    fn connect_and_roam_are_associations() {
        let ifx = nla(ATTR_IFINDEX, &4u32.to_ne_bytes());
        let mac = nla(ATTR_MAC, &[0x02, 0, 0, 0, 0, 7]);
        let bssid = Some("02:00:00:00:00:07".to_string());
        let status = |s: u16| nla(ATTR_STATUS_CODE, &s.to_ne_bytes());
        assert_eq!(
            parse(CMD_ROAM, &[ifx.clone(), mac.clone()]),
            Some(MlmeEvent::Associated { ifindex: 4, bssid: bssid.clone(), roam: true })
        );
        assert_eq!(
            parse(CMD_CONNECT, &[ifx.clone(), mac.clone(), status(0)]),
            Some(MlmeEvent::Associated { ifindex: 4, bssid, roam: false })
        );
        assert_eq!(parse(CMD_CONNECT, &[ifx.clone(), mac.clone(), status(1)]), None, "a failed connect");
        assert_eq!(parse(CMD_CONNECT, &[ifx.clone(), mac.clone()]), None, "no status: not known to be a success");
        assert_eq!(parse(CMD_ROAM, &[ifx, nla(ATTR_MAC, &[1, 2])]), Some(MlmeEvent::Associated { ifindex: 4, bssid: None, roam: true }));
        assert_eq!(parse(CMD_ROAM, &[mac]), None, "no interface index");
    }
}
