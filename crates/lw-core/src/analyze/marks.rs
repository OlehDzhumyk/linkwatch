//! The lookup "what linkwatch saw at the mark" (task 0428, docs/design/canary-mark-and-stats.md
//! §1.3). One pure function: it reads facts that the session and the report already hold and calls
//! the 0435 rule (`verdict::canary_health::report`). It changes no verdict and makes no new cause.
//!
//! Order (the first outcome that applies wins): not measured, canary not healthy, inside an
//! incident, a bad tick near, no fault. `canary_not_healthy` comes before `in_incident`, so a mark
//! never blames the network while the canary is not healthy; the row keeps the key of an
//! overlapping incident for the link.

use crate::analyze::TrustLevel;
use crate::model::Msg;
use crate::msg;
use crate::verdict::canary_health::{self, CanaryHealth, Facts, Reason};
use crate::verdict::text::Lang;
use chrono::{DateTime, Utc};

/// Limits of the lookup.
pub mod limits {
    /// A bad tick or a host stall this near to the mark (s, both sides) belongs to it: what a
    /// person feels comes some seconds after the fault, and the person clicks some seconds later.
    pub const MARK_NEAR_S: i64 = 30;
}
use limits::MARK_NEAR_S;

/// One incident of the report, as the lookup reads it.
#[derive(Debug, Clone, Copy)]
pub struct MarkIncident<'a> {
    /// The incident key, for the link.
    pub key: &'a str,
    pub start: DateTime<Utc>,
    /// `None`: the incident is still open.
    pub end: Option<DateTime<Utc>>,
    /// The existing headline words of the incident (`{where}`); no new words for a layer.
    pub place: &'a str,
}

impl MarkIncident<'_> {
    fn holds(&self, at: DateTime<Utc>) -> bool {
        at >= self.start && self.end.is_none_or(|e| at <= e)
    }
}

/// The facts at the mark time. Plain values: the caller (the session service) finds them.
#[derive(Debug, Clone, Copy)]
pub struct MarkFacts<'a> {
    /// The canary facts at `at` (`Facts::tick`; `host_stalled`: a host stall within
    /// [`MARK_NEAR_S`]). `health.at` is the mark time.
    pub health: Facts<'a>,
    /// Observer Trust of the report.
    pub trust: TrustLevel,
    /// `at` is inside the session and not in a monitor gap.
    pub measured: bool,
    pub incidents: &'a [MarkIncident<'a>],
    /// The times of the bad ticks of every path, any order.
    pub bad_ticks: &'a [DateTime<Utc>],
}

/// The outcome of the lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkOutcome {
    NotMeasured,
    CanaryNotHealthy(Reason),
    InIncident,
    /// A bad tick this many seconds from the mark.
    NearBad(i64),
    NoFault,
}

impl MarkOutcome {
    /// The stable code (`MarkMatch.outcome` in the API).
    pub const fn code(self) -> &'static str {
        match self {
            MarkOutcome::NotMeasured => "not_measured",
            MarkOutcome::CanaryNotHealthy(_) => "canary_not_healthy",
            MarkOutcome::InIncident => "in_incident",
            MarkOutcome::NearBad(_) => "near_bad",
            MarkOutcome::NoFault => "no_fault",
        }
    }
}

/// What linkwatch saw at the mark.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkMatch {
    pub outcome: MarkOutcome,
    /// The key of the incident that holds the mark time (also with `canary_not_healthy`).
    pub incident: Option<String>,
    /// The line, English text and code (`mk_*`); the UI translates the code.
    pub msg: Msg,
}

/// The lookup.
pub fn mark_match(f: &MarkFacts<'_>) -> MarkMatch {
    let at = f.health.at;
    let inside = f.incidents.iter().find(|i| i.holds(at));
    let incident = inside.map(|i| i.key.to_owned());
    let outcome = outcome(f, inside);
    let msg = match outcome {
        MarkOutcome::NotMeasured => msg!("mk_not_measured", "linkwatch did not measure at this time."),
        MarkOutcome::CanaryNotHealthy(r) => {
            msg!("mk_canary_not_healthy", "linkwatch cannot judge this time: canary not healthy ({reason}).", reason = r.code())
        }
        MarkOutcome::InIncident => {
            let place = inside.map_or("", |i| i.place);
            let start = inside.map(|i| start_words(i.start)).unwrap_or_default();
            msg!("mk_in_incident", "This time is inside incident {start}, {place}.", start = start, place = place)
        }
        MarkOutcome::NearBad(n) => msg!("mk_near_bad", "linkwatch saw a short fault {n} s from this time.", n = n),
        MarkOutcome::NoFault => msg!("mk_no_fault", "linkwatch saw no fault at this time."),
    };
    MarkMatch { outcome, incident, msg }
}

fn outcome(f: &MarkFacts<'_>, inside: Option<&MarkIncident<'_>>) -> MarkOutcome {
    if !f.measured {
        return MarkOutcome::NotMeasured;
    }
    if let CanaryHealth::NotHealthy(r) = canary_health::report(&f.health, f.trust) {
        return MarkOutcome::CanaryNotHealthy(r);
    }
    if inside.is_some() {
        return MarkOutcome::InIncident;
    }
    let at = f.health.at;
    let near = f.bad_ticks.iter().map(|t| (*t - at).num_seconds().abs()).filter(|d| *d <= MARK_NEAR_S).min();
    near.map_or(MarkOutcome::NoFault, MarkOutcome::NearBad)
}

/// The start of an incident in a line: UTC, to the second.
fn start_words(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// The line of `m` in `lang`, for a text surface (the support pack, the CLI). The web UI
/// translates `m.msg` by its code; the same words are in `locale_uk.ts` (`m.mk_*`).
pub fn line(m: &MarkMatch, lang: Lang) -> String {
    code_line(&m.msg, lang)
}

/// [`line`] from the stored message alone (its code `mk_*` and its arguments): a row that was
/// sent or kept as JSON has no [`MarkOutcome`] any more.
pub fn code_line(msg: &Msg, lang: Lang) -> String {
    if lang == Lang::En {
        return msg.text.clone();
    }
    let arg = |k: &str| msg.args.get(k).cloned().unwrap_or_default();
    match msg.code.as_str() {
        "mk_not_measured" => "linkwatch не вимірював у цей час.".to_owned(),
        "mk_canary_not_healthy" => format!("linkwatch не може оцінити цей час: канарка не в нормі ({}).", arg("reason")),
        "mk_in_incident" => format!("Цей час усередині інциденту {}, {}.", arg("start"), arg("place")),
        "mk_near_bad" => format!("linkwatch бачив короткий збій за {} с від цього часу.", arg("n")),
        "mk_no_fault" => "linkwatch не бачив збою в цей час.".to_owned(),
        _ => msg.text.clone(),
    }
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
