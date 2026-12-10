//! The start of the kept data in a report (ADR 0013 D4), and the findings that the session loader
//! makes from the last `retention` event (D3 guard 2 rule 5, the hard case of a budget below one
//! day).
//!
//! When older data of the session is not read (deleted, or outside the analysis window), the
//! loader pushes one made `start` event with a `gap_s` right before the first kept line. The
//! analyzer then treats the start of the kept data as the named gap of ADR 0011 (an existing
//! `BlindCause::MonitorGap`, no new value): an episode that is bad at the first kept tick of its
//! path is cut at its start, gets the `blinded` entry (timing, by `monitor_gap`) and at most
//! medium confidence. [`Kept::apply`] then puts the words of the cut in place of the words of a
//! restart: one `monitor_gaps` line, the finding `f_data_kept_from`, the blind of a cut episode
//! and the field `kept_from`. The made event does not go through `RunEnds` or the session gaps.

use crate::analyze::attribution::BlindCause;
use crate::analyze::{self, Report, limits::START_GAP_MIN_S};
use crate::model::{
    Envelope, EventKind, Msg, Record, RetentionClock, RetentionDeletion, RetentionEvent, RetentionRule, SCHEMA_VERSION, SessionMeta,
};
use crate::window::{Cut, CutBy};
use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use std::path::{Path, PathBuf};

/// The run of the made `start`: no line of a session has it.
const MADE_RUN: &str = "kept-data-start";

/// What one pass over a session knows about its kept data.
pub(super) struct Kept {
    cut: Option<Cut>,
    /// The `gap_s` of the made `start`: whole seconds from the session start to the kept start.
    gap_s: f64,
    pushed: bool,
    /// The folder name: a deletion of the retention event names its session by it.
    session: String,
    /// The deletion that cut the data: of this session, by a rule that deletes day files, of a day
    /// before the kept start; the newest such day, and of one day the last row (review 0326 r3 f1:
    /// a later pass that deletes only bundles does not change it).
    deleted_by: Option<(NaiveDate, RetentionRule)>,
    /// The newest `retention` event.
    last: Option<(DateTime<Utc>, RetentionEvent)>,
    /// Window mode: the data folder, whose saved retention state stands in when no `retention`
    /// event is inside the window (review r1 f9).
    state_dir: Option<PathBuf>,
}

impl Kept {
    pub(super) fn new(dir: &Path, from_day: Option<NaiveDate>, meta: Option<&SessionMeta>) -> Self {
        let cut = crate::window::cut(dir, from_day, meta);
        let gap_s = cut.map_or(0.0, |c| ((c.kept_from - c.session_start).num_seconds() as f64).max(START_GAP_MIN_S.floor() + 1.0));
        let session = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let state_dir = from_day.and(dir.parent().map(Path::to_path_buf));
        Self { cut, gap_s, pushed: false, session, deleted_by: None, last: None, state_dir }
    }

    /// The made `start` to push before the first line, once; `None` when nothing is cut.
    pub(super) fn start_before_first(&mut self) -> Option<Envelope> {
        let cut = self.cut.filter(|_| !std::mem::replace(&mut self.pushed, true))?;
        let rec =
            Record::Event(EventKind::Start { version: String::new(), gap_s: Some(self.gap_s), boot_id: String::new(), prev_boot_id: None });
        Some(Envelope { v: SCHEMA_VERSION, run: MADE_RUN.into(), seq: 0, ts: cut.kept_from, mono_ns: 0, rec })
    }

    /// Notes a `retention` event.
    pub(super) fn take(&mut self, env: &Envelope) {
        let Record::Event(EventKind::Retention(ev)) = &env.rec else { return };
        let kept_day = self.cut.map(|c| c.kept_from.date_naive());
        // A bundle row has the onset day of its bundle, not a deleted day (review b11 r3).
        let cuts = |d: &&RetentionDeletion| d.session == self.session && !is_bundle(d) && kept_day.is_none_or(|k| d.day < k);
        for d in ev.deleted.iter().filter(cuts) {
            if self.deleted_by.is_none_or(|(day, _)| d.day >= day) {
                self.deleted_by = Some((d.day, d.rule));
            }
        }
        if self.last.as_ref().is_none_or(|(t, _)| env.ts >= *t) {
            self.last = Some((env.ts, ev.clone()));
        }
    }

    /// The words of the cut and of the last retention event, in `report`.
    pub(super) fn apply(&self, report: &mut Report, tz: FixedOffset) {
        let saved = || self.state_dir.as_deref().and_then(crate::store::retention::status);
        if let Some(ev) = self.last.as_ref().map(|(_, ev)| ev.clone()).or_else(saved) {
            if let Some(m) = age_waits(&ev, tz) {
                push_finding(report, m);
            }
            if let Some(m) = over_budget(&ev) {
                push_finding(report, m);
            }
        }
        let Some(cut) = self.cut.filter(|_| self.pushed) else { return };
        report.kept_from = Some(cut.kept_from);
        let rule = match (cut.by, self.deleted_by.map(|(_, rule)| rule)) {
            (CutBy::Window, _) => "window",
            (CutBy::Deleted, Some(RetentionRule::Age)) => "age",
            (CutBy::Deleted, Some(RetentionRule::Budget)) => "budget",
            (CutBy::Deleted, Some(RetentionRule::FreeSpace)) => "free_space",
            (CutBy::Deleted, _) => "retention",
        };
        let from = local_time(cut.kept_from, tz);
        let day = cut.kept_from.with_timezone(&tz).format("%m-%d %H:%M");
        // The line that stage `context` writes for a restart gap (`notices`), replaced.
        let restart_line = format!("{day} monitor was not running for {:.0}s", self.gap_s);
        let line = format!("{day} kept data starts ({rule}): older data is not in this report");
        match report.monitor_gaps.iter_mut().find(|l| **l == restart_line) {
            Some(l) => *l = line,
            None => report.monitor_gaps.insert(0, line),
        }
        push_finding(
            report,
            crate::msg!(
                "f_data_kept_from",
                "The data of this report starts at {from} (rule: {rule}); older data of the session is not in it. An outage that runs at this time started before it.",
                from = from.clone(),
                rule = rule,
            ),
        );
        self.reword_blinds(report, &from);
    }

    /// The blind of a cut episode and the session blind name the kept start, not a restart.
    fn reword_blinds(&self, report: &mut Report, from: &str) {
        let secs = format!("{:.0}", self.gap_s);
        let ours = |m: &Msg, code: &str| m.code == code && m.args.get("secs") == Some(&secs);
        for ep in &mut report.episodes {
            for b in ep.finding.blinded.iter_mut().filter(|b| b.by == BlindCause::MonitorGap && ours(&b.msg, "b_monitor_gap_start")) {
                b.msg = crate::msg!(
                    "b_data_kept_from", // analyze::BLIND_DATA_KEPT_FROM (msg! takes a literal)
                    "The data before {from} is not in this report: the real start and the first state of this outage are not known.",
                    from = from,
                );
            }
        }
        let session_s = report.hours * 3600.0;
        let gap_s = self.gap_s;
        report.session_blinds.retain_mut(|b| {
            if b.by != BlindCause::MonitorGap || b.msg.code != "sb_monitor_gap" {
                return true;
            }
            let Some(total) = b.msg.args.get("secs").and_then(|s| s.parse::<f64>().ok()) else { return true };
            let rest = total - gap_s;
            if rest < 0.5 {
                return false;
            }
            let (old, new) = (format!("{total:.0}"), format!("{rest:.0}"));
            b.msg.text = b.msg.text.replacen(&old, &new, 1);
            b.msg.args.insert("secs".into(), new);
            b.share_pct = if session_s > 0.0 { (rest * 100.0 / session_s).min(100.0) } else { 0.0 };
            true
        });
    }
}

fn push_finding(report: &mut Report, m: Msg) {
    report.findings.push(m.text.clone());
    report.findings_msg.push(m);
}

/// A row of an evidence bundle, not of a day: its `bundle` mark (`budget` and `free_space` delete
/// both). A `bundle_*` row is always a bundle, also in an event of a dev build before the mark.
fn is_bundle(d: &RetentionDeletion) -> bool {
    d.bundle || matches!(d.rule, RetentionRule::BundleAge | RetentionRule::BundleShare)
}

/// A time in a finding: date, minute and zone of the session.
fn local_time(t: DateTime<Utc>, tz: FixedOffset) -> String {
    format!("{} {}", t.with_timezone(&tz).format("%Y-%m-%d %H:%M"), analyze::zone_label(tz))
}

/// Why age deletion waits or runs slowly (ADR 0013 D3 guard 2 rule 5 and guard 6); `None` while
/// it runs at full speed.
fn age_waits(ev: &RetentionEvent, tz: FixedOffset) -> Option<Msg> {
    let n = ev.age_backlog_days;
    let at = |t: Option<DateTime<Utc>>| t.map_or_else(|| "-".to_string(), |t| local_time(t, tz));
    if let (Some(days), RetentionClock::Stable | RetentionClock::Suspect) = (ev.ahead_days, ev.clock) {
        return Some(crate::msg!(
            "f_retention_age_waits_ahead",
            "The clock moved {days} days ahead of the newest data at {at}: age deletion runs slowly.",
            days = days,
            at = at(ev.ahead_at),
        ));
    }
    match ev.clock {
        RetentionClock::Unsynced => Some(crate::msg!(
            "f_retention_age_waits",
            "Age deletion waits: the clock is not in sync since {since} ({n} old days kept).",
            since = at(ev.since),
            n = n,
        )),
        RetentionClock::Hold => Some(crate::msg!(
            "f_retention_age_waits_hold",
            "Age deletion waits after a clock step until {until} ({n} old days kept).",
            until = at(ev.until),
            n = n,
        )),
        RetentionClock::Suspect if n > 0 => Some(crate::msg!(
            "f_retention_age_waits_slow",
            "Age deletion runs slowly while the clock is newly synced ({n} old days left).",
            n = n
        )),
        _ => None,
    }
}

/// The data dir stays over `max_bytes` with protected data only (the hard case "budget smaller
/// than one day").
fn over_budget(ev: &RetentionEvent) -> Option<Msg> {
    let bytes = ev.over_budget_bytes.filter(|b| *b > 0)?;
    Some(crate::msg!(
        "f_retention_over_budget",
        "The data folder stays {mib} MiB over the byte budget (max_bytes): only data that is never deleted is left (today, yesterday, an open outage).",
        mib = format!("{:.0}", (bytes as f64 / (1024.0 * 1024.0)).ceil()),
    ))
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
