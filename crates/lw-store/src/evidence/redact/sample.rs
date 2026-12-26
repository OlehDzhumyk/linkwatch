//! The bundle rules of a sample: one path in one tick, with roles for addresses.

use super::probe::{multi, probe};
use super::{Obj, link};
use crate::model::{Sample, Sample6};
use chrono::{DateTime, Utc};
use serde_json::Value;

pub(super) fn sample(ts: DateTime<Utc>, s: &Sample) -> Value {
    let Sample {
        iface,
        role,
        link: link_state,
        gw,
        isp,
        net,
        tcp,
        dns,
        dns_class,
        dns_answer,
        dns_used,
        rx_delta,
        tx_delta,
        state,
        speedtest_active,
        overrun,
        scan_active,
        scan_external,
        t,
        freq_mhz,
        pkt_delta,
        v6,
    } = s;
    // The IPv6 probe results: no reader of a bundle asked for them yet.
    let Sample6 { gw6: _, net6: _, tcp6: _, dns6: _, dns6_class: _, state6 } = v6;
    // Without a read link the gateway is not known: a DNS server then gets the role of its scope.
    let gateway = link_state.as_ref().and_then(|l| l.gateway);
    Obj::new(ts, "sample")
        .put("t", t)
        .put("iface", iface)
        .put("role", role)
        .put("state", state)
        .put_read("link", link_state.as_ref().map(link))
        .put("gw", probe(gw.as_ref(), gateway))
        .put("isp", probe(isp.as_ref(), gateway))
        .put("net", multi(net))
        .put("tcp", tcp.as_ref().map(multi))
        .put("dns", probe(dns.as_ref(), gateway))
        .put("dns_class", dns_class)
        .put("dns_answer", dns_answer)
        .put("dns_used", dns_used)
        .put_read("rx_delta", *rx_delta)
        .put_read("tx_delta", *tx_delta)
        .put("speedtest_active", speedtest_active)
        .put("overrun", overrun)
        .put("scan_active", scan_active)
        // `true`: another program scanned in this tick; `false`: none did. Absent: not known (no
        // listener, a cable, an older session).
        .put("scan_external", scan_external)
        .put("freq_mhz", freq_mhz)
        .put("pkt_delta", pkt_delta)
        // The IPv6 state of the path, with the words of `state`. Absent: IPv6 was not measured.
        .put("state6", state6)
        .done()
}
