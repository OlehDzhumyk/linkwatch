//! The `check` line of the escalation rule (task 0432, docs/ADVISOR.md phase 3). The rule and its
//! input are in lw-run (`escalate_input::advice`), which the web and the run call too; this file
//! only gives the item its words. The readiness block reads it as every other line: its code is
//! in `lw_config::RULES`, so `[advisor] accept` silences it.

use crate::text::Phrase;
use crate::text::local::WIRED_FIX;
use crate::text::report as t;
use crate::{Level, Line, item};
use chrono::{DateTime, Utc};
use lw_config::Config;
use lw_run::escalate_input::{BlindCause, Escalation, Step, advice, blind_name, limits};

/// The line of the host of `cfg` now, or None.
pub(crate) fn line_now(cfg: &Config) -> Option<Line> {
    line_at(cfg, Utc::now())
}

/// The line of the host of `cfg` at `now`, or None.
pub(crate) fn line_at(cfg: &Config, now: DateTime<Utc>) -> Option<Line> {
    advice(cfg, now).map(|e| line_of(&e))
}

/// The item: the evidence (the incidents and the blind) and the step as the fix. A caveat, never
/// `FAIL`: a blind weakens a conclusion, it does not stop the measurement.
fn line_of(e: &Escalation) -> Line {
    let starts: Vec<String> = e.incidents.iter().map(|s| s.format("%Y-%m-%d %H:%M UTC").to_string()).collect();
    let detail = t::ESC_DETAIL
        .arg("n", e.incidents.len())
        .arg("days", limits::WINDOW_DAYS)
        .sub("blind", blind_words(e.blind))
        .arg("code", blind_name(e.blind))
        .arg("starts", starts.join(", "));
    let fix = match e.step {
        Step::CablePath => WIRED_FIX.p(),
        Step::PowerSaveOff => t::ESC_FIX_POWER_SAVE.p(),
        Step::Diagnose => t::ESC_FIX_DIAGNOSE.p(),
        Step::Deep => t::ESC_FIX_DEEP.p(),
        Step::SendPack => t::ESC_FIX_PACK.p(),
    };
    item(Level::Warn, t::ESC_NAME.p(), detail, Some(fix)).code(e.step.code())
}

/// The words of a blind (the web has the same words in `esc.blind.*`).
fn blind_words(b: BlindCause) -> Phrase {
    match b {
        BlindCause::BusyChannel => t::BLIND_BUSY_CHANNEL.p(),
        BlindCause::WeakSignal => t::BLIND_WEAK_SIGNAL.p(),
        BlindCause::ClockUnsynced => t::BLIND_CLOCK_UNSYNCED.p(),
        BlindCause::PowerSave => t::BLIND_POWER_SAVE.p(),
        BlindCause::Vpn => t::BLIND_VPN.p(),
        BlindCause::MonitorGap => t::BLIND_MONITOR_GAP.p(),
        BlindCause::ObserverPolluted => t::BLIND_OBSERVER_POLLUTED.p(),
        BlindCause::SelfTraffic => t::BLIND_SELF_TRAFFIC.p(),
        BlindCause::OwnSpeedTests => t::BLIND_OWN_SPEED_TESTS.p(),
        BlindCause::IspHopUnknown => t::BLIND_ISP_HOP_UNKNOWN.p(),
        BlindCause::GatewaySilent => t::BLIND_GATEWAY_SILENT.p(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::readiness::{ReadyLevel, assess, assess_in};

    /// The fixture of task 0432 (lw-run `escalate_input::FIXTURE`): 3 inconclusive incidents on
    /// 2026-03-02 that a busy channel blinded.
    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/compat/escalate");

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).map(|t| t.to_utc()).unwrap_or_default()
    }

    fn cfg(accept: &[&str]) -> Config {
        let text = format!(
            "data_dir = {FIXTURE:?}\n[[interfaces]]\nname = \"wlo1\"\nrole = \"wifi\"\n[[interfaces]]\nname = \"eth0\"\nrole = \"ethernet\"\n"
        );
        let mut c = Config::from_toml(&text).expect("the config parses");
        c.advisor.accept = accept.iter().map(|a| a.to_string()).collect();
        c
    }

    /// Reject 1, `check`: the fixture gives the item of the web and the run (code, blind, the 3
    /// starts) in the readiness block; 2 incidents give none; an accepted code is silent.
    #[test]
    fn the_fixture_gives_one_escalate_diagnose_item_in_the_readiness_block() {
        let next_day = at("2026-03-03T00:00:00Z");
        let line = line_at(&cfg(&[]), next_day).expect("one line");
        let r = assess(std::slice::from_ref(&line), &cfg(&[]));
        assert_eq!(r.level, ReadyLevel::GoWithCaveats);
        let top = r.top.expect("the item is the top action");
        assert_eq!(top.code, "escalate_diagnose");
        assert_eq!(
            top.evidence,
            "3 incidents in 7 days ended inconclusive, hidden by a busy Wi-Fi channel (busy_channel): 2026-03-02 08:00 UTC, 2026-03-02 12:00 UTC, \
             2026-03-02 20:00 UTC (threshold: fewer than 3 incidents in 7 days end inconclusive with the same blind)"
        );
        assert_eq!(top.fix, "raise the evidence level: sudo linkwatch level diagnose, then restart the service");
        let uk = assess_in(&[line.localized(Lang::Uk)], &cfg(&[]), Lang::Uk).top.expect("uk");
        assert_eq!(uk.code, "escalate_diagnose");
        assert!(uk.evidence.starts_with("інцидентів за 7 днів, які не вдалося віднести до причини: 3;"), "{}", uk.evidence);
        assert!(uk.evidence.contains("умова «зайнятий канал Wi-Fi» (busy_channel)"), "words, not only the code: {}", uk.evidence);
        assert!(line_at(&cfg(&[]), at("2026-03-09T10:00:00Z")).is_none(), "2 incidents give none");
        // Accepted: the rule skips the code; with both accepted there is no line at all.
        let deep = line_at(&cfg(&["escalate_diagnose"]), next_day).expect("deep is due");
        assert_eq!(deep.code, "escalate_deep");
        assert!(line_at(&cfg(&["escalate_diagnose", "escalate_deep"]), next_day).is_none(), "accepted codes give none");
    }
}
