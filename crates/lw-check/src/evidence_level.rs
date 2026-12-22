//! The check line of the evidence level (task 0431, docs/design/evidence-levels.md §7). `check` is
//! another process (under sudo it can always read the journal), so it does not test its own
//! access: it reads the last `evidence_level` event of the running session and the drop-in file.
//! The item is never `FAIL` and has no readiness code: a level that is not met reduces evidence,
//! not measurement.

use crate::text::local as t;
use crate::{Level, Line, item};
use lw_config::Config;
use lw_config::evidence::{DROPIN_PATH, RESTART_LINE, Sources};
use lw_model::{EvidenceLevel, EvidenceLevelEvent, LevelSource};
use std::path::Path;

/// What the item reads: the running session (None: linkwatch is not running) and its last level
/// event (None: none yet), whether the drop-in of `diagnose` is present, and whether the check
/// runs inside the service at its start (its own session has no heartbeat yet: review r1 f3).
pub(crate) struct Seen {
    pub live: Option<Option<EvidenceLevelEvent>>,
    pub dropin: bool,
    pub in_service: bool,
}

/// The item of `cfg` on this host now.
pub(crate) fn item_now(cfg: &Config) -> Line {
    let now = chrono::Utc::now();
    let live = lw_run::level_task::live_session_dir(&cfg.data_dir, now, cfg.intervals.heartbeat_s)
        .map(|dir| lw_run::level_task::last_level_event(&dir));
    let seen = Seen { live, dropin: Path::new(DROPIN_PATH).exists(), in_service: crate::start::in_service() };
    item_of(cfg.evidence.level, &seen, &|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
}

/// The table of design §7. `local` writes the end of `deep` in local time.
pub(crate) fn item_of(configured: EvidenceLevel, seen: &Seen, local: &dyn Fn(chrono::DateTime<chrono::Utc>) -> String) -> Line {
    let name = || t::EVIDENCE_NAME.p();
    if seen.dropin && !configured.sources().journal {
        return item(Level::Warn, t::EVIDENCE_SHORT_NAME.p(), t::EVIDENCE_DROPIN.p(), Some(t::EVIDENCE_DROPIN_FIX.p()));
    }
    let level = configured.as_str();
    // The service records its own level as an event; a session found now is not yet its own.
    if seen.in_service {
        return item(Level::Info, name(), t::EVIDENCE_IN_SERVICE.arg("level", level), None);
    }
    let Some(live) = &seen.live else {
        return item(Level::Warn, name(), t::EVIDENCE_NOT_RUNNING.arg("level", level), None);
    };
    let Some(ev) = live else {
        return item(Level::Info, name(), t::EVIDENCE_NOT_RECORDED.arg("level", level), None);
    };
    // The key was changed after the start: the run still has the level before (design §8 row 3).
    if configured.sources().journal && !ev.configured.sources().journal {
        let fix = t::EVIDENCE_RESTART_FIX.arg("line", RESTART_LINE);
        return item(Level::Warn, name(), t::EVIDENCE_NOT_RESTARTED.p(), Some(fix));
    }
    let journal_fix = || Some(t::EVIDENCE_JOURNAL_FIX.p());
    let no_journal = ev.not_met.contains(&LevelSource::Journal);
    match ev.level {
        EvidenceLevel::Deep => {
            let until = ev.until.map_or_else(|| crate::text::report::VALUE.arg("v", ""), |u| t::EVIDENCE_UNTIL.arg("at", local(u)));
            if no_journal {
                let detail = t::EVIDENCE_DEEP_NO_JOURNAL.sub("until", until).sub("no_journal", t::EVIDENCE_NO_JOURNAL.p());
                item(Level::Warn, name(), detail, journal_fix())
            } else {
                item(Level::Ok, name(), t::EVIDENCE_DEEP.sub("until", until), None)
            }
        }
        EvidenceLevel::Diagnose if no_journal => item(Level::Warn, name(), t::EVIDENCE_NO_JOURNAL.p(), journal_fix()),
        EvidenceLevel::Diagnose => item(Level::Ok, name(), t::EVIDENCE_DIAGNOSE.p(), None),
        EvidenceLevel::Basic => item(Level::Ok, name(), t::EVIDENCE_BASIC.p(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_model::LevelWhy;

    fn ev(level: EvidenceLevel, configured: EvidenceLevel, not_met: Vec<LevelSource>) -> Option<Option<EvidenceLevelEvent>> {
        let until = (level == EvidenceLevel::Deep).then(|| chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default());
        Some(Some(EvidenceLevelEvent { level, configured, until, why: LevelWhy::Start, not_met }))
    }

    fn line(configured: EvidenceLevel, live: Option<Option<EvidenceLevelEvent>>, dropin: bool) -> String {
        let i = item_of(configured, &Seen { live, dropin, in_service: false }, &|_| "LOCAL".into()).into_item();
        assert_ne!(i.level, Level::Fail, "the item is never FAIL");
        assert_eq!(i.code, "", "the item is not a readiness code");
        let tag = match i.level {
            Level::Ok => "OK",
            Level::Info => "INFO",
            Level::Warn | Level::Fail => "WARN",
        };
        let fix = i.fix.map(|f| format!(" | fix: {f}")).unwrap_or_default();
        format!("{tag} {} {}{fix}", i.name, i.detail)
    }

    /// Reject (b) and the table of design §7.
    #[test]
    fn the_check_line_follows_the_last_level_event_of_the_running_session() {
        use EvidenceLevel::{Basic, Deep, Diagnose};
        let rows = [
            (Basic, ev(Basic, Basic, vec![]), false, "OK evidence level basic"),
            (Diagnose, ev(Diagnose, Diagnose, vec![]), false, "OK evidence level diagnose (journal)"),
            (
                Diagnose,
                ev(Diagnose, Diagnose, vec![LevelSource::Journal]),
                true,
                "WARN evidence level diagnose: set, not met (journal not readable) | fix: sudo linkwatch level diagnose, then restart",
            ),
            (Basic, ev(Deep, Basic, vec![]), false, "OK evidence level deep until LOCAL"),
            (Basic, ev(Basic, Basic, vec![]), true, "WARN evidence journal group present, level basic | fix: sudo linkwatch level basic"),
            (Diagnose, None, true, "WARN evidence level diagnose: not known, linkwatch is not running"),
            (
                Diagnose,
                ev(Basic, Basic, vec![]),
                true,
                "WARN evidence level diagnose: set, not met (linkwatch not restarted) | fix: restart the service: sudo systemctl daemon-reload && sudo systemctl restart linkwatch",
            ),
            (Basic, Some(None), false, "INFO evidence level basic: not recorded yet by the running session"),
            // r1 f8: `deep` over `diagnose` keeps the journal; a journal that does not open shows.
            (
                Diagnose,
                ev(Deep, Diagnose, vec![LevelSource::Journal]),
                true,
                "WARN evidence level deep until LOCAL; diagnose: set, not met (journal not readable) | fix: sudo linkwatch level diagnose, then restart",
            ),
        ];
        for (configured, live, dropin, want) in rows {
            assert_eq!(line(configured, live, dropin), want);
        }
    }

    /// Review r1 f3: the start check runs inside the service before its session has a heartbeat.
    /// It must not say "not running" there, nor show the level of the run before a restart.
    #[tokio::test]
    async fn the_start_check_of_the_service_gives_no_not_running_warn() {
        let dir = std::env::temp_dir().join(format!("lw-level-start-{}", std::process::id()));
        let mut cfg = Config { data_dir: dir.clone(), ..Config::default() };
        cfg.interfaces = vec![lw_config::IfaceConfig { name: "lo".into(), role: Some(lw_model::IfaceRole::Ethernet) }];
        cfg.router.enabled = false;
        cfg.evidence.level = EvidenceLevel::Diagnose;
        let ours = |items: Vec<crate::Item>| items.into_iter().find(|i| i.name == t::EVIDENCE_NAME.en).map(|i| (i.level, i.detail));
        let by_hand = ours(crate::check(&cfg, |_| String::new()).await);
        let at_start = ours(crate::check_at_start(&cfg).await);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(by_hand, Some((Level::Warn, "diagnose: not known, linkwatch is not running".into())));
        assert_eq!(at_start, Some((Level::Info, "diagnose: this run records the level in force in its events".into())));
        let stale = Seen { live: ev(EvidenceLevel::Deep, EvidenceLevel::Basic, vec![]), dropin: false, in_service: true };
        assert_eq!(item_of(EvidenceLevel::Basic, &stale, &|_| "LOCAL".into()).level, Level::Info, "not the run before");
    }

    /// Task 0638: stop, start in the same session, then `check`. The `summary.json` of the first run
    /// stays, and the line shows the level of the run of now.
    #[test]
    fn after_a_restart_that_continues_the_session_the_line_has_the_level_in_force() {
        use lw_model::{EventKind, Record};
        let data = std::env::temp_dir().join(format!("lw-level-restart-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&data).unwrap();
        let cfg = Config { data_dir: data.clone(), ..Config::default() };
        let detail = || item_now(&cfg).into_item().detail;
        let level = || {
            let ev = EvidenceLevelEvent {
                level: EvidenceLevel::Basic,
                configured: EvidenceLevel::Basic,
                until: None,
                why: LevelWhy::Start,
                not_met: vec![],
            };
            vec![Record::Event(EventKind::EvidenceLevel(ev)), Record::Heartbeat { uptime_s: 0.0 }]
        };
        let now = chrono::Utc::now();
        let mut s = lw_store::synth::SynthSession::create(&data, &lw_store::synth::meta("s1", now), now).unwrap();
        s.write(now, level());
        s.write(now, vec![Record::Event(EventKind::Stop { reason: "signal".into() })]);
        std::fs::write(s.dir().join(lw_store::SUMMARY_FILE), "{}").unwrap();
        let stopped = detail();
        let (mut s, _) = s.restart("run2", "synth", now).unwrap();
        s.write(now, level());
        let restarted = detail();
        let _ = std::fs::remove_dir_all(&data);
        assert_eq!((stopped.as_str(), restarted.as_str()), ("basic: not known, linkwatch is not running", "basic"));
    }
}
