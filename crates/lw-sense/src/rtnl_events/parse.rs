//! rtnetlink datagrams to the few facts the listener reads. Untrusted lengths are checked by
//! `wifi::netlink`; a short message of a known type is an error, other types are skipped.

use crate::model::IpFamily;
use crate::wifi::netlink::{Attr, Msg, find, parse_attrs, parse_messages};
use anyhow::{Context, Result};
use std::net::IpAddr;

// <linux/rtnetlink.h>
pub(super) const RTM_NEWLINK: u16 = 16;
const RTM_DELLINK: u16 = 17;
pub(super) const RTM_GETLINK: u16 = 18;
const RTM_NEWADDR: u16 = 20;
const RTM_DELADDR: u16 = 21;
pub(super) const RTM_GETADDR: u16 = 22;
const RTM_NEWROUTE: u16 = 24;
const RTM_DELROUTE: u16 = 25;
pub(super) const RTM_GETROUTE: u16 = 26;
const RTM_NEWNEIGH: u16 = 28;
pub(super) const RTM_GETNEIGH: u16 = 30;
/// Sizes of `ifinfomsg`, `ifaddrmsg`, `rtmsg` and `ndmsg`: the attributes start after them.
pub(super) const IFINFOMSG: usize = 16;
pub(super) const IFADDRMSG: usize = 8;
pub(super) const RTMSG: usize = 12;
pub(super) const NDMSG: usize = 12;

const AF_UNSPEC: u8 = 0;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const IFLA_IFNAME: u16 = 3;
const IFLA_CARRIER: u16 = 33;
const IFF_LOWER_UP: u32 = 0x1_0000;
const IFA_ADDRESS: u16 = 1;
const IFA_LOCAL: u16 = 2;
const RTA_OUT_IF: u16 = 4;
const RTA_GATEWAY: u16 = 5;
const RTA_PRIORITY: u16 = 6;
const RTA_TABLE: u16 = 15;
const RT_TABLE_MAIN: u32 = 254;
const RTN_UNICAST: u8 = 1;
const NDA_DST: u16 = 1;
const NDA_LLADDR: u16 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kernel {
    Link { gone: bool, index: u32, flags: u32, name: Option<String>, carrier: bool },
    Addr { gone: bool, index: u32, scope: u8, addr: IpAddr },
    DefaultRoute { gone: bool, index: u32, family: IpFamily, metric: u32, gateway: Option<IpAddr> },
    Neigh { index: u32, addr: IpAddr, state: u16, mac: Option<[u8; 6]> },
}

/// The facts of one datagram.
pub(super) fn datagram(buf: &[u8]) -> Result<Vec<Kernel>> {
    let mut out = Vec::new();
    for msg in parse_messages(buf)? {
        let fact = match msg.ty {
            RTM_NEWLINK | RTM_DELLINK => link(&msg)?,
            RTM_NEWADDR | RTM_DELADDR => addr(&msg)?,
            RTM_NEWROUTE | RTM_DELROUTE => route(&msg)?,
            RTM_NEWNEIGH => neigh(&msg)?,
            _ => None,
        };
        out.extend(fact);
    }
    Ok(out)
}

/// The fixed header of `len` bytes and the attributes after it.
fn split<'a>(msg: &Msg<'a>, len: usize) -> Result<(&'a [u8], Vec<Attr<'a>>)> {
    let head = msg.payload.get(..len).context("rtnetlink message too short")?;
    Ok((head, parse_attrs(&msg.payload[len..])?))
}

fn u32_at(head: &[u8], at: usize) -> u32 {
    head.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_ne_bytes)
}

fn family_of(af: u8) -> Option<IpFamily> {
    match af {
        AF_INET => Some(IpFamily::V4),
        AF_INET6 => Some(IpFamily::V6),
        _ => None,
    }
}

fn ip(a: Attr<'_>) -> Option<IpAddr> {
    if let Ok(v4) = <[u8; 4]>::try_from(a.data) {
        return Some(IpAddr::from(v4));
    }
    <[u8; 16]>::try_from(a.data).ok().map(IpAddr::from)
}

fn link(msg: &Msg<'_>) -> Result<Option<Kernel>> {
    let (head, attrs) = split(msg, IFINFOMSG)?;
    // A bridge or IPv6 message about a link (`ifi_family` set) is not the link itself.
    if head[0] != AF_UNSPEC {
        return Ok(None);
    }
    let flags = u32_at(head, 8);
    let carrier = find(&attrs, IFLA_CARRIER).and_then(|a| a.u8()).map_or(flags & IFF_LOWER_UP != 0, |c| c != 0);
    let name = find(&attrs, IFLA_IFNAME).map(|a| a.string());
    Ok(Some(Kernel::Link { gone: msg.ty == RTM_DELLINK, index: u32_at(head, 4), flags, name, carrier }))
}

fn addr(msg: &Msg<'_>) -> Result<Option<Kernel>> {
    let (head, attrs) = split(msg, IFADDRMSG)?;
    // IFA_LOCAL is the own address; on point-to-point links IFA_ADDRESS is the peer.
    let own = find(&attrs, IFA_LOCAL).or_else(|| find(&attrs, IFA_ADDRESS)).and_then(ip);
    Ok(own.map(|addr| Kernel::Addr { gone: msg.ty == RTM_DELADDR, index: u32_at(head, 4), scope: head[3], addr }))
}

fn route(msg: &Msg<'_>) -> Result<Option<Kernel>> {
    let (head, attrs) = split(msg, RTMSG)?;
    let table = find(&attrs, RTA_TABLE).and_then(|a| a.u32()).unwrap_or(u32::from(head[4]));
    let (Some(family), 0, RT_TABLE_MAIN, RTN_UNICAST) = (family_of(head[0]), head[1], table, head[7]) else {
        return Ok(None);
    };
    let Some(index) = find(&attrs, RTA_OUT_IF).and_then(|a| a.u32()) else {
        return Ok(None);
    };
    let metric = find(&attrs, RTA_PRIORITY).and_then(|a| a.u32()).unwrap_or(0);
    let gateway = find(&attrs, RTA_GATEWAY).and_then(ip);
    Ok(Some(Kernel::DefaultRoute { gone: msg.ty == RTM_DELROUTE, index, family, metric, gateway }))
}

fn neigh(msg: &Msg<'_>) -> Result<Option<Kernel>> {
    let (head, attrs) = split(msg, NDMSG)?;
    // Bridge forwarding entries use the same message with another family.
    if family_of(head[0]).is_none() {
        return Ok(None);
    }
    let state = u16::from_ne_bytes([head[8], head[9]]);
    let mac = find(&attrs, NDA_LLADDR).and_then(|a| <[u8; 6]>::try_from(a.data).ok());
    Ok(find(&attrs, NDA_DST).and_then(ip).map(|addr| Kernel::Neigh { index: u32_at(head, 4), addr, state, mac }))
}
