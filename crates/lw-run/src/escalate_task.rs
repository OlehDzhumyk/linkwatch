//! The escalation advice of the run (task 0432, docs/ADVISOR.md phase 3). At most once a day, off
//! the tick loop, it asks the one rule through [`crate::escalate_input::advice`] (the input of
//! `check` and the web too) and says each code once in a session, with its evidence: the blind and
//! the start of each counted incident.

use super::*;
use crate::escalate_input::{Escalation, advice, blind_name, limits as rule};
use chrono::{DateTime, Utc};

mod limits {
    use std::time::Duration;

    /// The first look waits after the start, so a start does not load the host (as the daily
    /// summaries, ADR 0013 D6 rule 2).
    pub(super) const FIRST_LOOK: Duration = Duration::from_secs(10 * 60);
    /// Then one look a day: the input changes once a day, when the summary of a day is written.
    pub(super) const EVERY: Duration = Duration::from_secs(24 * 3600);
}

/// The codes already said in this session.
#[derive(Default)]
pub(crate) struct Said(HashSet<&'static str>);

impl Said {
    /// The line to say for `found`, once per code; None when there is nothing new.
    pub(crate) fn say(&mut self, found: Option<Escalation>) -> Option<String> {
        let e = found?;
        self.0.insert(e.step.code()).then(|| line(&e))
    }
}

/// The one line of an item: code, evidence (blind and incidents), and the step by name; the words
/// of each step are in `check` and the web UI (EN, UK), not again here.
fn line(e: &Escalation) -> String {
    let starts: Vec<String> = e.incidents.iter().map(|t| t.format("%Y-%m-%d %H:%M UTC").to_string()).collect();
    let step = serde_json::to_value(e.step).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
    format!(
        "advisor [{}]: {} incidents in {} days ended inconclusive, hidden by {}: {}; next step: {step} \
         (linkwatch check, docs/ADVISOR.md phase 3)",
        e.step.code(),
        e.incidents.len(),
        rule::WINDOW_DAYS,
        blind_name(e.blind),
        starts.join(", "),
    )
}

/// One look: the advice of the config at `now`, read on a blocking thread (small files).
async fn look(cfg: Arc<Config>, now: DateTime<Utc>) -> Option<Escalation> {
    tokio::task::spawn_blocking(move || advice(&cfg, now)).await.ok().flatten()
}

pub(super) async fn escalate_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let mut said = Said::default();
    let mut wait = limits::FIRST_LOOK;
    while !sleep_or_stop(&mut rx, wait).await {
        if let Some(text) = said.say(look(ctx.cfg.clone(), Utc::now()).await) {
            warn!("{text}");
        }
        wait = limits::EVERY;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escalate_input::FIXTURE;

    fn cfg(roles: &[(&str, &str)]) -> Config {
        let mut text = format!("data_dir = {FIXTURE:?}\n");
        for (name, role) in roles {
            text.push_str(&format!("[[interfaces]]\nname = {name:?}\nrole = {role:?}\n"));
        }
        Config::from_toml(&text).expect("the config parses")
    }

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).map(|t| t.to_utc()).unwrap_or_default()
    }

    /// Reject 1, the run: the fixture gives the item of `check` and the web (code, blind, the 3
    /// starts), said once; a later look with the same code says nothing; 2 incidents say nothing.
    #[test]
    fn the_run_says_the_fixture_item_once_with_its_evidence() {
        let c = cfg(&[("wlo1", "wifi"), ("eth0", "ethernet")]);
        let mut said = Said::default();
        let first = said.say(advice(&c, at("2026-03-03T00:00:00Z"))).expect("the item is said");
        assert_eq!(
            first,
            "advisor [escalate_diagnose]: 3 incidents in 7 days ended inconclusive, hidden by busy_channel: \
             2026-03-02 08:00 UTC, 2026-03-02 12:00 UTC, 2026-03-02 20:00 UTC; next step: diagnose \
             (linkwatch check, docs/ADVISOR.md phase 3)"
        );
        assert_eq!(said.say(advice(&c, at("2026-03-04T00:00:00Z"))), None, "each code once");
        let mut fresh = Said::default();
        assert_eq!(fresh.say(advice(&c, at("2026-03-09T10:00:00Z"))), None, "2 incidents give none");
        // Another code is new: Wi-Fi only gets the physical step first.
        let wifi = said.say(advice(&cfg(&[("wlo1", "wifi")]), at("2026-03-03T00:00:00Z"))).expect("a new code");
        assert!(wifi.starts_with("advisor [no_wired_path]: 3 incidents"), "{wifi}");
    }
}
