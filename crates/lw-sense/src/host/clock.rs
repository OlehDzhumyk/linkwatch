//! Clock synchronization: which NTP daemon runs, and what chrony reports (H10).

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

/// One read of the clock state of the host. Default: nothing was read.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct ClockRead {
    /// See [`super::clock_synced`].
    pub synced: Option<bool>,
    /// As `HostSample::clock_offset_ms`.
    pub offset_ms: Option<f64>,
    /// As `HostSample::clock_max_error_ms`.
    pub max_error_ms: Option<f64>,
}

/// [`super::clock_read`] of a Linux host for the source `source`; `tracking` asks chrony, at most once.
///
/// Only chrony gives the two numbers (task 0667). `adjtimex` is no source: the systemd unit blocks it.
pub(super) fn clock_read_of(source: Option<&str>, tracking: impl FnOnce() -> Option<ChronyTracking>) -> ClockRead {
    let only = |synced| ClockRead { synced, ..ClockRead::default() };
    match source {
        // systemd-timesyncd writes this file only after a sync.
        Some("systemd-timesyncd") => only(Some(true)),
        Some("chrony") => tracking().map_or_else(ClockRead::default, |t| ClockRead {
            synced: Some(t.synced),
            // Without a time source the numbers are those of the last one, or 0.
            offset_ms: t.synced.then(|| stored_ms(t.offset_s)).flatten(),
            max_error_ms: t.synced.then(|| stored_ms(t.max_error_s)).flatten(),
        }),
        Some(_) => ClockRead::default(),
        None => only(Some(false)),
    }
}

/// Milliseconds with three decimals (1 us): a longer number says nothing more and fills the disk.
fn stored_ms(secs: f64) -> Option<f64> {
    // `+ 0.0`: a very small negative offset is 0, not -0.
    secs.is_finite().then(|| (secs * 1e6).round() / 1e3 + 0.0)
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
                Some(s) => clock_read_of(source, t(s)).synced,
                None => clock_read_of(source, || None).synced,
            };
            assert_eq!(got, want, "{case}");
        }
    }

    /// Task 0667: only a synchronized chrony gives the offset and the largest error; no other state gives a 0.
    #[test]
    fn only_a_synchronized_chrony_gives_the_offset() {
        let t = |synced| Some(ChronyTracking { synced, stratum: 3, offset_s: -0.000_250_4, max_error_s: 0.0125 });
        let numbers = |source, answer| {
            let r = clock_read_of(source, || answer);
            (r.offset_ms, r.max_error_ms)
        };
        assert_eq!(numbers(Some("chrony"), t(true)), (Some(-0.25), Some(12.5)));
        assert_eq!(stored_ms(-1e-9).map(f64::to_bits), Some(0), "0, never -0");
        for (source, answer) in [
            (Some("chrony"), t(false)),
            (Some("chrony"), None),
            (Some("systemd-timesyncd"), t(true)),
            (Some("ntpd"), t(true)),
            (None, t(true)),
        ] {
            assert_eq!(numbers(source, answer), (None, None), "{source:?} {answer:?}");
        }
    }
}
