//! The guest rules of a sample: the addresses of the link and of the DNS server go.

use super::hide_addresses;
use crate::model::{MultiResult, ProbeRefusal, ProbeResult, Sample, Sample6};

/// The addresses of the link and the address of the DNS server asked.
pub(super) fn strip_sample(s: &mut Sample) {
    let Sample {
        link,
        gw,
        isp,
        net,
        tcp,
        dns,
        v6,
        // As stored: the path, its state, codes, flags, times and counts of this host.
        iface: _,
        role: _,
        dns_class: _,
        dns_answer: _,
        dns_used: _,
        rx_delta: _,
        tx_delta: _,
        state: _,
        speedtest_active: _,
        overrun: _,
        scan_active: _,
        scan_external: _,
        t: _,
        freq_mhz: _,
        pkt_delta: _,
    } = s;
    let Sample6 { gw6, net6, tcp6, dns6, dns6_class: _, state6: _ } = v6;
    // An unread link stays `null`: it has no address, and "no link" would be a wrong fact.
    link.iter_mut().for_each(hide_addresses);
    [gw, isp, dns, gw6, dns6].into_iter().flatten().for_each(strip_probe);
    // As stored: counts and times of several targets, with no address of one.
    for MultiResult { ok: _, of: _, rtt_ms: _, host_ms: _ } in [Some(net), tcp.as_mut(), net6.as_mut(), tcp6.as_mut()].into_iter().flatten()
    {
    }
}

/// The server names the resolver of the home. The rest is a result, a time, an error code, and the role of the sender of
/// a refusal with two numbers of its message (task 0668).
fn strip_probe(p: &mut ProbeResult) {
    let ProbeResult { ok: _, rtt_ms: _, err: _, server, host_ms: _, refused } = p;
    if let Some(ProbeRefusal { by: _, icmp_type: _, code: _ }) = refused {}
    *server = None;
}
