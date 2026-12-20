//! Clock synchronization: which NTP daemon runs, and what chrony reports (H10).

use std::path::Path;

/// Active NTP time-sync daemon detected via its runtime marker, if any.
/// Note: `/run/chrony` reflects a running `chronyd` instance rather than individual poll lock state.
pub fn clock_sync_source() -> Option<&'static str> {
    if Path::new("/run/systemd/timesync/synchronized").exists() {
        return Some("systemd-timesyncd");
    }
    if std::fs::metadata("/run/chrony").is_ok() {
        return Some("chrony");
    }
    if Path::new("/run/ntpd.pid").exists() || Path::new("/run/openntpd").exists() {
        return Some("ntpd");
    }
    None
}

/// Clock state as `chronyd` reports it (`chronyc tracking`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChronyTracking {
    /// Leap status is not "unsynchronised", a reference is selected and the stratum is valid.
    pub synced: bool,
    pub stratum: u16,
    /// Current offset of the system clock from NTP time, seconds (positive: fast).
    pub offset_s: f64,
    /// Upper bound of the clock error: |offset| + root delay / 2 + root dispersion, seconds.
    pub max_error_s: f64,
}

const CHRONY_CMD_PORT: u16 = 323;
const CHRONY_REQ_TRACKING: u16 = 33;
const CHRONY_RPY_TRACKING: u16 = 5;
/// The request is padded to the reply length (chrony refuses shorter ones: no amplification).
const CHRONY_TRACKING_LEN: usize = 104;

/// Asks the local `chronyd` (127.0.0.1:323, unprivileged) for its tracking state.
/// `None` when chrony does not answer within 300 ms (not running, or `cmdport 0`).
pub fn chrony_tracking() -> Option<ChronyTracking> {
    let sock = std::net::UdpSocket::bind(("127.0.0.1", 0)).ok()?;
    sock.set_read_timeout(Some(std::time::Duration::from_millis(300))).ok()?;
    sock.connect(("127.0.0.1", CHRONY_CMD_PORT)).ok()?;
    let seq = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1);
    sock.send(&chrony_tracking_request(seq)).ok()?;
    let mut buf = [0u8; 512];
    let n = sock.recv(&mut buf).ok()?;
    parse_chrony_tracking(&buf[..n], seq)
}

pub(super) fn chrony_tracking_request(seq: u32) -> [u8; CHRONY_TRACKING_LEN] {
    let mut r = [0u8; CHRONY_TRACKING_LEN];
    r[0] = 6; // protocol version
    r[1] = 1; // request
    r[4..6].copy_from_slice(&CHRONY_REQ_TRACKING.to_be_bytes());
    r[8..12].copy_from_slice(&seq.to_be_bytes());
    r
}

/// chrony's 32-bit float: 7-bit signed exponent, 25-bit signed coefficient.
pub(super) fn chrony_float(x: u32) -> f64 {
    let mut exp = (x >> 25) as i32;
    if exp >= 1 << 6 {
        exp -= 1 << 7;
    }
    exp -= 25;
    let mut coef = (x & ((1 << 25) - 1)) as i64;
    if coef >= 1 << 24 {
        coef -= 1 << 25;
    }
    coef as f64 * 2f64.powi(exp)
}

pub(super) fn parse_chrony_tracking(d: &[u8], seq: u32) -> Option<ChronyTracking> {
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    if d.len() < CHRONY_TRACKING_LEN || d[1] != 2 || u16_at(4)? != CHRONY_REQ_TRACKING || u16_at(6)? != CHRONY_RPY_TRACKING {
        return None;
    }
    // status 0 = success; the sequence must be ours.
    if u16_at(8)? != 0 || u32_at(16)? != seq {
        return None;
    }
    let b = 28; // reply header
    let ref_id = u32_at(b)?;
    let stratum = u16_at(b + 24)?;
    let leap = u16_at(b + 26)?;
    // chrony sends the correction still to apply; the clock offset has the opposite sign.
    let offset_s = -chrony_float(u32_at(b + 40)?);
    let root_delay = chrony_float(u32_at(b + 64)?);
    let root_disp = chrony_float(u32_at(b + 68)?);
    Some(ChronyTracking {
        synced: leap != 3 && ref_id != 0 && stratum > 0 && stratum < 16,
        stratum,
        offset_s,
        max_error_s: offset_s.abs() + root_delay.abs() / 2.0 + root_disp.abs(),
    })
}

/// Whether the clock is NTP-synchronized: `Some(true)` only when a source says so. For chrony
/// this asks the daemon (H10: a running daemon that lost its servers is not a synchronized
/// clock). A daemon that cannot be asked (chrony with `cmdport 0`, ntpd) is `None`, unknown,
/// not synchronized (task 0541, audit f6). No daemon at all: `Some(false)`.
pub fn clock_synced() -> Option<bool> {
    clock_synced_of(clock_sync_source(), chrony_tracking)
}

/// [`clock_synced`] for the source `source`; `tracking` asks chrony.
fn clock_synced_of(source: Option<&str>, tracking: impl FnOnce() -> Option<ChronyTracking>) -> Option<bool> {
    match source {
        // systemd-timesyncd writes this file only after a sync.
        Some("systemd-timesyncd") => Some(true),
        Some("chrony") => tracking().map(|t| t.synced),
        Some(_) => None,
        None => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0541 (audit f6): "cannot read the NTP state" is unknown, not synchronized; "read and
    /// unsynced" is `Some(false)`.
    #[test]
    fn an_unreadable_ntp_state_is_unknown_not_synced() {
        let t = |synced| move || Some(ChronyTracking { synced, stratum: 3, offset_s: 0.0, max_error_s: 0.01 });
        // (case, source, chrony answer, expected)
        type Row<'a> = (&'a str, Option<&'a str>, Option<bool>, Option<bool>);
        let rows: [Row; 6] = [
            ("chrony silent (cmdport 0)", Some("chrony"), None, None),
            ("chrony answers unsynced", Some("chrony"), Some(false), Some(false)),
            ("chrony answers synced", Some("chrony"), Some(true), Some(true)),
            ("ntpd pid only", Some("ntpd"), None, None),
            ("timesyncd synchronized", Some("systemd-timesyncd"), None, Some(true)),
            ("no daemon", None, None, Some(false)),
        ];
        for (case, source, answer, want) in rows {
            let got = match answer {
                Some(s) => clock_synced_of(source, t(s)),
                None => clock_synced_of(source, || None),
            };
            assert_eq!(got, want, "{case}");
        }
    }
}
