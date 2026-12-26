//! The sample of a tick with every field set. No literal here has `..`.

use super::*;

fn probe() -> ProbeResult {
    let refused = Some(ProbeRefusal { by: RefusedBy::Own, icmp_type: 3, code: 1 });
    ProbeResult { ok: true, rtt_ms: Some(1.0), err: Some(text()), server: Some(IP), host_ms: Some(1.0), refused }
}

fn multi() -> MultiResult {
    MultiResult { ok: 1, of: 3, rtt_ms: Some(1.0), host_ms: Some(1.0) }
}

pub(super) fn link() -> LinkState {
    let v6 = Link6 { ipv6: Some(IP6), ipv6_dad_failed: true, gateway6: Some(IP6) };
    LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(IP),
        prefix_len: Some(24),
        gateway: Some(IP),
        rx_bytes: 1,
        tx_bytes: 1,
        v6,
    }
}

/// In full on purpose, not from `base_sample`: a new field must stop the build here (task 0184).
pub(super) fn sample() -> Sample {
    Sample {
        v6: Sample6 {
            gw6: Some(probe()),
            net6: Some(multi()),
            tcp6: Some(multi()),
            dns6: Some(probe()),
            dns6_class: Some(Dns6Class::Host),
            state6: Some(PathState::Ok),
        },
        iface: text(),
        role: IfaceRole::Wifi,
        link: Some(link()),
        gw: Some(probe()),
        isp: Some(probe()),
        net: multi(),
        tcp: Some(multi()),
        dns: Some(probe()),
        rx_delta: Some(1),
        tx_delta: Some(1),
        state: PathState::Ok,
        speedtest_active: true,
        overrun: true,
        scan_active: true,
        scan_external: Some(true),
        t: Some(at()),
        freq_mhz: Some(5180),
        dns_class: Some(DnsClass::Router),
        dns_answer: Some(DnsAnswer::Servfail),
        dns_used: Some(true),
        pkt_delta: Some(1),
    }
}
