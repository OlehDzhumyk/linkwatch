//! The inputs of the check: one letter per tick of two paths, `wlo1` (Wi-Fi) and `eth0` (wired),
//! both with carrier and an address. Every probe of a dead path times out.

use super::*;

/// One tick of both paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Letter {
    /// `O`: both paths up, on time.
    Ok,
    /// `D`: both paths dead, on time.
    Dead,
    /// `W`: `wlo1` dead, `eth0` up, on time.
    WifiDead,
    /// `H`: `eth0` dead, `wlo1` up, on time.
    EthDead,
    /// `S`: a late tick (overrun), both paths dead: a host stall.
    Stall,
    /// `L`: a late tick, both paths up (`LATE_OK`).
    LateOk,
    /// `N`: on time, our scan runs on `wlo1`, `wlo1` dead, `eth0` up (class own).
    Scan,
    /// `X`: on time, our scan runs on `wlo1`, both paths dead (`SCAN_DEAD`: `eth0` is evidence on
    /// base, `EvidenceUnderOwn` on `t3/w8-tick`).
    ScanDead,
    /// `U`: on time, the gateways answer, the internet is dead on both paths (`UP_DEAD`).
    UpDead,
}

const CODES: [(Letter, char); 9] = [
    (Letter::Ok, 'O'),
    (Letter::Dead, 'D'),
    (Letter::WifiDead, 'W'),
    (Letter::EthDead, 'H'),
    (Letter::Stall, 'S'),
    (Letter::LateOk, 'L'),
    (Letter::Scan, 'N'),
    (Letter::ScanDead, 'X'),
    (Letter::UpDead, 'U'),
];

impl Letter {
    /// The letters of the sweep (`U` is only in named rows).
    pub(super) const SWEEP: [Letter; 8] =
        [Letter::Ok, Letter::Dead, Letter::WifiDead, Letter::EthDead, Letter::Stall, Letter::LateOk, Letter::Scan, Letter::ScanDead];

    pub(super) fn code(self) -> char {
        CODES.iter().find(|(l, _)| *l == self).map_or('?', |(_, c)| *c)
    }

    fn of(c: char) -> Letter {
        CODES.iter().find(|(_, k)| *k == c).map(|(l, _)| *l).unwrap_or_else(|| panic!("no letter {c:?}"))
    }

    /// The host was late in the tick (`Late::host_late`).
    pub(super) fn late(self) -> bool {
        matches!(self, Letter::Stall | Letter::LateOk)
    }

    /// The internet answers on the path of `role`.
    fn up(self, role: IfaceRole) -> bool {
        match self {
            Letter::Ok | Letter::LateOk => true,
            Letter::WifiDead | Letter::Scan => role != IfaceRole::Wifi,
            Letter::EthDead => role == IfaceRole::Wifi,
            Letter::Dead | Letter::Stall | Letter::ScanDead | Letter::UpDead => false,
        }
    }
}

/// The ticks of `parts` in order: each word of letters `n` times (`[("D", 5), ("SWW", 8)]`).
pub(super) fn word(parts: &[(&str, usize)]) -> Vec<Letter> {
    parts.iter().flat_map(|(w, n)| std::iter::repeat_n(w.chars().map(Letter::of).collect::<Vec<_>>(), *n).flatten()).collect()
}

/// The ticks as runs of one letter: `D5 O S W2`.
pub(super) fn show(ticks: &[Letter]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(first) = ticks.get(i) {
        let n = ticks[i..].iter().take_while(|t| *t == first).count();
        out.push(if n == 1 { first.code().to_string() } else { format!("{}{n}", first.code()) });
        i += n;
    }
    out.join(" ")
}

/// The sample of the path `iface` in the tick `t` (as `stall_tests::sample`).
pub(super) fn sample(iface: &str, role: IfaceRole, t: Letter) -> Sample {
    let up = t.up(role);
    let probe = if up || t == Letter::UpDead { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
    Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState {
            v6: Default::default(),
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
            prefix_len: Some(24),
            gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
            rx_bytes: 0,
            tx_bytes: 0,
        }),
        gw: Some(probe),
        isp: None,
        net: MultiResult { ok: if up { 3 } else { 0 }, of: 3, rtt_ms: up.then_some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: t.late(),
        scan_active: matches!(t, Letter::Scan | Letter::ScanDead) && role == IfaceRole::Wifi,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    }
}
