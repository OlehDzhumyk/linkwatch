//! The opt-in statistics digest (task 0429, docs/design/canary-mark-and-stats.md §2.3). It decides
//! when a digest is due; the numbers and the words come from `lw_session::stats` through the
//! [`DigestBuilder`] that the binary installs (lw-run imports no lw-session). No analysis here.
//!
//! - `weekly`: the first look at or after Monday 08:00 local time when the summary of the Sunday
//!   before exists, or 24 h later at the latest. `monthly`: the same on the 1st, for the month
//!   before.
//! - One digest per period. `<data_dir>/.digest-state.json` keeps the last period sent, so a restart
//!   does not send twice. After a long stop, only the newest missed period goes.
//! - Off by default; `alerts.enabled = false` sends none (the run has no notifier then).

use super::*;
use crate::config::AlertDigest;
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use lw_core::verdict::text::Lang;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

mod limits {
    /// The local hour of the digest (owner answer 3a): the summary of the last day exists by then.
    pub(super) const DIGEST_HOUR: u32 = 8;
    /// A digest goes at the latest this long after its time, also without the last summary.
    pub(super) const DIGEST_WAIT: chrono::TimeDelta = chrono::TimeDelta::hours(24);
    /// How often the task looks at the clock.
    pub(super) const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(300);
}
use limits::*;

/// The state file in the data dir.
pub const DIGEST_STATE_FILE: &str = ".digest-state.json";

/// The period of one digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestPeriod {
    /// The 7 days ending on the Sunday before.
    Week,
    /// The calendar month before.
    Month,
}

/// One due digest: its period, the last UTC day of it, and the local time it became due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Due {
    pub period: DigestPeriod,
    pub end: NaiveDate,
    pub at: NaiveDateTime,
}

/// The newest period of `kind` whose digest time is at or before `now` (local), when it was not
/// sent yet (`last`: the last day of the last period sent).
pub(crate) fn due(kind: AlertDigest, now: NaiveDateTime, last: Option<NaiveDate>) -> Option<Due> {
    let hour = NaiveTime::from_hms_opt(DIGEST_HOUR, 0, 0)?;
    let today = now.date();
    let (period, start_day) = match kind {
        AlertDigest::Off => return None,
        AlertDigest::Weekly => (DigestPeriod::Week, today - TimeDelta::days(i64::from(today.weekday().num_days_from_monday()))),
        AlertDigest::Monthly => (DigestPeriod::Month, today.with_day(1)?),
    };
    let mut at = start_day.and_time(hour);
    if at > now {
        at = match period {
            DigestPeriod::Week => at - TimeDelta::days(7),
            DigestPeriod::Month => start_day.pred_opt()?.with_day(1)?.and_time(hour),
        };
    }
    let end = at.date().pred_opt()?;
    (last.is_none_or(|l| l < end)).then_some(Due { period, end, at })
}

/// Whether a due digest goes now: the summary of its last day exists, or it waited
/// [`DIGEST_WAIT`].
pub(crate) fn ready(d: &Due, now: NaiveDateTime, last_day_summarized: bool) -> bool {
    last_day_summarized || now >= d.at + DIGEST_WAIT
}

/// The two functions of the session service that the task calls (`lw_session::stats`).
#[derive(Clone, Copy)]
pub struct DigestBuilder {
    /// Whether some session has the summary of this UTC day.
    pub summarized: fn(&Path, NaiveDate) -> bool,
    /// The title and the body of the digest of the period ending on the day.
    pub text: fn(&Path, DigestPeriod, NaiveDate, Lang) -> (String, String),
}

static BUILDER: OnceLock<DigestBuilder> = OnceLock::new();

/// Makes `b` the digest builder of this process (the first call wins). Without it, no digest.
pub fn install_digest_builder(b: DigestBuilder) {
    let _ = BUILDER.set(b);
}

/// `.digest-state.json`.
#[derive(Debug, Serialize, Deserialize)]
struct State {
    v: u32,
    /// The last day of the last period sent.
    last: NaiveDate,
}

fn read_state(data_dir: &Path) -> Option<NaiveDate> {
    let bytes = std::fs::read(data_dir.join(DIGEST_STATE_FILE)).ok()?;
    serde_json::from_slice::<State>(&bytes).ok().map(|s| s.last)
}

fn write_state(data_dir: &Path, last: NaiveDate) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(&State { v: 1, last }).map_err(std::io::Error::other)?;
    store::write_atomic(&data_dir.join(DIGEST_STATE_FILE), &bytes)
}

/// The task: runs only with a notifier (alerts on) and a digest kind other than `off`.
pub(super) async fn digest_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let (kind, Some(tx), Some(b)) = (ctx.cfg.alerts.digest, ctx.notifier.clone(), BUILDER.get().copied()) else {
        while !sleep_or_stop(&mut rx, LOOK_EVERY).await {}
        return Ok(());
    };
    let lang = if ctx.cfg.alerts.lang == config::AlertLang::Uk { Lang::Uk } else { Lang::En };
    let dir = ctx.cfg.data_dir.clone();
    loop {
        let now = Local::now().naive_local();
        let d2 = dir.clone();
        let last = tokio::task::spawn_blocking(move || read_state(&d2)).await.unwrap_or_default();
        if let Some(d) = due(kind, now, last) {
            let d2 = dir.clone();
            let msg = tokio::task::spawn_blocking(move || {
                ready(&d, now, (b.summarized)(&d2, d.end)).then(|| (b.text)(&d2, d.period, d.end, lang))
            })
            .await
            .ok()
            .flatten();
            if let Some((title, body)) = msg {
                tx.send(notify::AlertMsg { key: format!("digest:{}", d.end), title, body, urgent: false });
                let d2 = dir.clone();
                if let Ok(Err(e)) = tokio::task::spawn_blocking(move || write_state(&d2, d.end)).await {
                    warn!("digest: state file not written ({e}); the digest can go again after a restart");
                }
            }
        }
        if sleep_or_stop(&mut rx, LOOK_EVERY).await {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, m: u32, d: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, 0, 0).unwrap()
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// Task 0429: with the default config no digest message is sent, at any hour of a year.
    #[test]
    fn the_default_config_sends_no_digest() {
        assert_eq!(config::Config::default().alerts.digest, AlertDigest::Off);
        let start = at(2026, 1, 1, 0);
        assert!((0..24 * 366).all(|h| due(AlertDigest::Off, start + TimeDelta::hours(h), None).is_none()));
    }

    #[test]
    fn a_weekly_digest_is_due_from_monday_8_00_for_the_week_to_sunday_once() {
        // 2026-03-09 is a Monday.
        assert_eq!(due(AlertDigest::Weekly, at(2026, 3, 9, 7), Some(day(2026, 3, 1))), None, "before 08:00: the week before was sent");
        let d = due(AlertDigest::Weekly, at(2026, 3, 9, 8), Some(day(2026, 3, 1))).expect("due at 08:00");
        assert_eq!((d.period, d.end, d.at), (DigestPeriod::Week, day(2026, 3, 8), at(2026, 3, 9, 8)));
        assert_eq!(due(AlertDigest::Weekly, at(2026, 3, 12, 20), Some(day(2026, 3, 8))), None, "sent once");
        // A long stop: only the newest missed week goes.
        let late = due(AlertDigest::Weekly, at(2026, 4, 1, 12), Some(day(2026, 3, 1))).unwrap();
        assert_eq!(late.end, day(2026, 3, 29));
    }

    #[test]
    fn a_monthly_digest_waits_for_the_last_summary_at_most_24_h() {
        let d = due(AlertDigest::Monthly, at(2026, 3, 1, 9), None).expect("due on the 1st");
        assert_eq!((d.period, d.end), (DigestPeriod::Month, day(2026, 2, 28)));
        assert!(!ready(&d, at(2026, 3, 1, 9), false), "the summary of the last day is not there yet");
        assert!(ready(&d, at(2026, 3, 1, 10), true));
        assert!(ready(&d, at(2026, 3, 2, 8), false), "24 h later at the latest");
        assert_eq!(due(AlertDigest::Monthly, at(2026, 3, 1, 7), None).map(|d| d.end), Some(day(2026, 1, 31)), "before 08:00 on the 1st");
    }
}
