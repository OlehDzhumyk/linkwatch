//! The route from an own IPv4 address back to a peer (task 0576, rule E5 of docs/design/home-mode.md §6):
//! one `RTM_GETROUTE` for each call, so the answer has the policy routes of this moment. It needs no
//! permission. The call can wait for [`limits::ANSWER_TIMEOUT`]: use a blocking thread and hold no lock.
//!
//! | The kernel says | Result |
//! |---|---|
//! | a unicast route by an interface | that interface |
//! | the same with a gateway, more than one next hop, or a tunnel header | the interface, `via_gateway` |
//! | an own address, a broadcast, a blackhole, an error, nothing in time, a cut or strange answer | None |
//! | an IPv6 address (but not an IPv4-mapped one) | not asked: None |

use crate::model::{PeerRoute, as_v4};
use crate::wifi::netlink::{Attr, MsgBuilder, NLM_F_REQUEST, find, parse_attrs, parse_messages};
use std::net::{Ipv4Addr, SocketAddr};

// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "peer_route/sys_other.rs"]
mod sys;

mod limits {
    use std::time::Duration;

    /// Longest wait for the answer of the kernel. The kernel makes it inside the send, so this only
    /// bounds a fault. The web layer stops waiting at the same time (`lw_web::limits::ROUTE_WAIT`).
    pub(super) const ANSWER_TIMEOUT: Duration = Duration::from_millis(500);
}

// <linux/rtnetlink.h>, <linux/in.h>
const RTM_NEWROUTE: u16 = 24;
const RTM_GETROUTE: u16 = 26;
const RTMSG: usize = 12;
const AF_INET: u8 = 2;
const RTN_UNICAST: u8 = 1;
const RTA_DST: u16 = 1;
const RTA_SRC: u16 = 2;
const RTA_OUT_IFACE: u16 = 4;
const RTA_GATEWAY: u16 = 5;
const RTA_MULTIPATH: u16 = 9;
const RTA_VIA: u16 = 18;
const RTA_ENCAP: u16 = 22;
const RTA_IP_PROTO: u16 = 27;
const RTA_SPORT: u16 = 28;
const RTA_DPORT: u16 = 29;
const IPPROTO_TCP: u8 = 6;
/// The number of the one request on its socket.
const SEQ: u32 = 1;

/// The route of an answer of this TCP connection, now. None: not known, so no access.
#[must_use]
pub fn read(peer: SocketAddr, local: SocketAddr) -> Option<PeerRoute> {
    route_of(&sys::ask(&question(peer, local)?)?)
}

/// The question for the two ends of a connection. None: an IPv6 address that is not IPv4-mapped.
fn question(peer: SocketAddr, local: SocketAddr) -> Option<Vec<u8>> {
    let v4 = |a: SocketAddr| Some((as_v4(a.ip().to_canonical())?, a.port()));
    Some(request(v4(peer)?, v4(local)?))
}

/// The route in an answer of the kernel, with the name that the interface has now.
fn route_of(answer: &[u8]) -> Option<PeerRoute> {
    let (index, via_gateway) = parse(answer)?;
    Some(PeerRoute { iface: sys::name_of(index)?, via_gateway })
}

/// The question: an own packet from `local` to `peer`. The protocol and the ports are there because a
/// policy rule can name them.
fn request(peer: (Ipv4Addr, u16), local: (Ipv4Addr, u16)) -> Vec<u8> {
    let mut rtmsg = [0u8; RTMSG];
    // Family, and the length of each address in bits.
    (rtmsg[0], rtmsg[1], rtmsg[2]) = (AF_INET, 32, 32);
    MsgBuilder::with_header(RTM_GETROUTE, NLM_F_REQUEST, SEQ, &rtmsg)
        .attr(RTA_DST, &peer.0.octets())
        .attr(RTA_SRC, &local.0.octets())
        .attr(RTA_IP_PROTO, &[IPPROTO_TCP])
        .attr(RTA_SPORT, &local.1.to_be_bytes())
        .attr(RTA_DPORT, &peer.1.to_be_bytes())
        .finish()
}

/// The index of the interface, and whether the route has a gateway. An error message of the kernel is not
/// a route message, so it gives None too.
fn parse(answer: &[u8]) -> Option<(u32, bool)> {
    let msg = parse_messages(answer).ok()?.into_iter().find(|m| m.ty == RTM_NEWROUTE && m.seq == SEQ)?;
    let (head, attrs) = msg.payload.split_at_checked(RTMSG)?;
    let attrs: Vec<Attr<'_>> = parse_attrs(attrs).ok()?;
    if (head[0], head[7]) != (AF_INET, RTN_UNICAST) {
        return None;
    }
    let via_gateway = [RTA_GATEWAY, RTA_MULTIPATH, RTA_VIA, RTA_ENCAP].iter().any(|k| find(&attrs, *k).is_some());
    Some((find(&attrs, RTA_OUT_IFACE)?.u32()?, via_gateway))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wifi::netlink::NLMSG_ERROR;
    use crate::wifi::netlink::tests::{nla, nlmsg};

    const PEER: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 50), 50_000);
    const LOCAL: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 10), 8080);

    /// An answer of the kernel: `rtmsg` of type `kind`, then the attributes.
    fn route(kind: u8, attrs: &[Vec<u8>]) -> Vec<u8> {
        let head = [AF_INET, 32, 0, 0, 254, 0, 0, kind, 0, 2, 0, 0];
        nlmsg(RTM_NEWROUTE, 0, SEQ, &[&head[..], &attrs.concat()].concat())
    }

    #[test]
    fn the_question_has_the_two_ends_of_the_connection() {
        let req = request(PEER, LOCAL);
        let msgs = parse_messages(&req).unwrap();
        assert_eq!((msgs.len(), msgs[0].ty, msgs[0].flags), (1, 26, NLM_F_REQUEST));
        let (head, attrs) = msgs[0].payload.split_at(12);
        // The strict check of the kernel wants 32 bits for each address and zeros after them.
        assert_eq!(head, [2, 32, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let got: Vec<(u16, Vec<u8>)> = parse_attrs(attrs).unwrap().iter().map(|a| (a.kind, a.data.to_vec())).collect();
        let want = [
            (1, vec![192, 0, 2, 50]),
            (2, vec![192, 0, 2, 10]),
            (27, vec![6]),
            (28, 8080u16.to_be_bytes().to_vec()),
            (29, 50_000u16.to_be_bytes().to_vec()),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn the_question_keeps_the_ends_and_takes_ipv4_mapped_addresses() {
        let mapped = |(ip, port): (Ipv4Addr, u16)| SocketAddr::new(ip.to_ipv6_mapped().into(), port);
        assert_eq!(question(mapped(PEER), mapped(LOCAL)), Some(request(PEER, LOCAL)));
    }

    #[test]
    fn only_a_unicast_route_gives_an_interface() {
        let out = || nla(RTA_OUT_IFACE, &3u32.to_ne_bytes());
        let other_seq = {
            let mut m = route(RTN_UNICAST, &[out()]);
            m[8..12].copy_from_slice(&9u32.to_ne_bytes());
            m
        };
        let mut ipv6 = route(RTN_UNICAST, &[out()]);
        ipv6[16] = 10;
        let mut cut = route(RTN_UNICAST, &[out()]);
        cut.truncate(cut.len() - 2);
        // The literals 1 (unicast) and 5 (gateway) are the numbers of the kernel: they prove the constants.
        let rows = [
            ("on the network of the interface", route(1, &[nla(RTA_DST, &[192, 0, 2, 50]), out()]), Some((3, false))),
            ("a gateway", route(RTN_UNICAST, &[out(), nla(5, &[192, 0, 2, 1])]), Some((3, true))),
            ("an IPv6 gateway", route(RTN_UNICAST, &[out(), nla(RTA_VIA, &[0; 18])]), Some((3, true))),
            ("a tunnel header", route(RTN_UNICAST, &[out(), nla(RTA_ENCAP, &[0; 4])]), Some((3, true))),
            ("more than one next hop", route(RTN_UNICAST, &[out(), nla(RTA_MULTIPATH, &[0; 8])]), Some((3, true))),
            ("an own address (local)", route(2, &[out()]), None),
            ("a blackhole", route(6, &[]), None),
            ("no interface", route(RTN_UNICAST, &[]), None),
            ("an interface of 2 bytes", route(RTN_UNICAST, &[nla(RTA_OUT_IFACE, &[3, 0])]), None),
            ("an error", nlmsg(NLMSG_ERROR, 0, SEQ, &(-101i32).to_ne_bytes()), None),
            ("the answer to another question", other_seq, None),
            ("another family", ipv6, None),
            ("cut", cut, None),
            ("a short header", nlmsg(RTM_NEWROUTE, 0, SEQ, &[AF_INET, 32]), None),
            ("a bad attribute", route(RTN_UNICAST, &[out(), vec![9, 0, 1, 0]]), None),
            ("nothing", Vec::new(), None),
        ];
        for (case, answer, want) in rows {
            assert_eq!(parse(&answer), want, "{case}");
        }
    }

    /// Only the kernel can prove that it takes the question from a program without rights, and what the bytes
    /// of its answer are. The question is about loopback: the only address that each host has. A neighbour
    /// of another own address can be a broadcast address, which has no route to a peer (task 0851).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_kernel_answers_a_program_without_rights() {
        use crate::wifi::netlink::NLMSG_HDRLEN;
        let lo = (Ipv4Addr::LOCALHOST, 1);
        let mut answer = sys::ask(&request(lo, lo)).unwrap();
        assert_eq!(parse_messages(&answer).unwrap()[0].ty, RTM_NEWROUTE, "a route, not an error");
        assert_eq!(route_of(&answer), None, "the type is local: no route to a peer");
        assert_eq!(read(lo.into(), lo.into()), None);
        let v6 = |s: &str| SocketAddr::new(s.parse().unwrap(), 1);
        assert_eq!(read(v6("2001:db8::50"), v6("2001:db8::10")), None);
        // The same answer with the type of a route to a peer: the interface and its name are of the kernel.
        answer[NLMSG_HDRLEN + 7] = RTN_UNICAST;
        assert_eq!(route_of(&answer), Some(PeerRoute { iface: "lo".into(), via_gateway: false }));
    }
}
