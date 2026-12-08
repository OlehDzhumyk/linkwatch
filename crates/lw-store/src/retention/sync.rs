//! The "in sync" reading of the age rule (ADR 0013 D3 guard 2, review 0448 f2).
//!
//! The ADR names the kernel flag (`ntp_adjtime`, STA_UNSYNC). Its call needs `unsafe`, which the
//! workspace forbids, and no crate in the lock file has a safe wrapper. So only a time daemon that
//! proves a sync counts:
//! - systemd-timesyncd: `/run/systemd/timesync/synchronized` exists only after a sync on this
//!   boot;
//! - chrony: a tracking answer that says synced (leap status, reference, stratum).
//!
//! A pid file of ntpd or openntpd, or a chrony that does not answer, proves nothing: "not in
//! sync", so no age deletion; budget and free space still bound the disk, and the `check` line
//! says why age deletion waits. A daemon that loses its sync later and lets the clock step is
//! covered by the step check against CLOCK_BOOTTIME (`hold`).

use lw_sense::host::ChronyTracking;

/// The clock is in sync by a proof of the time daemon (see the module doc).
pub(crate) fn synced() -> bool {
    decide(lw_sense::host::clock_sync_source(), lw_sense::host::chrony_tracking)
}

/// `source`: the time daemon found by its runtime marker; `chrony`: asks chrony for tracking.
fn decide(source: Option<&str>, chrony: impl FnOnce() -> Option<ChronyTracking>) -> bool {
    match source {
        Some("systemd-timesyncd") => true,
        Some("chrony") => chrony().is_some_and(|t| t.synced),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracking(synced: bool) -> Option<ChronyTracking> {
        Some(ChronyTracking { synced, stratum: if synced { 3 } else { 0 }, offset_s: 0.0, max_error_s: 0.01 })
    }

    #[test]
    fn only_a_daemon_that_proves_a_sync_counts() {
        let rows: [(&str, Option<&str>, Option<ChronyTracking>, bool); 6] = [
            ("timesyncd: the file exists only after a sync", Some("systemd-timesyncd"), None, true),
            ("chrony answers synced", Some("chrony"), tracking(true), true),
            ("chrony answers not synced", Some("chrony"), tracking(false), false),
            ("chrony does not answer", Some("chrony"), None, false),
            ("an ntpd pid file only", Some("ntpd"), None, false),
            ("no time daemon", None, None, false),
        ];
        for (name, source, chrony, want) in rows {
            assert_eq!(decide(source, || chrony), want, "{name}");
        }
    }
}
