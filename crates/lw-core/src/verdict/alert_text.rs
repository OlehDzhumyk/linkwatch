//! The words of the outage alert (task 0420): the headline of the live verdict
//! ([`live_only::headline`]), who is to blame and how sure, and how long the outage lasted, in
//! one language. The run sends them to ntfy (when alerts are on) and to the web UI (always).
//!
//! The title is short (ntfy shows it in one line; the notifier cuts it at 180 characters): it
//! names who is to blame. The sentence and the details go in the body.

use super::text::{Lang, localized};
use super::{Headline, LiveVerdict, live_only};

/// Title and body of one alert message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertText {
    pub title: String,
    pub body: String,
}

/// Who the outage alert blames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blame {
    /// The network: the measuring host ran on time. The report gives the final attribution.
    Network,
    /// The measuring host stalled ([`LiveVerdict::host_stall_caveat`]): not the network.
    Host,
}

impl Blame {
    /// Who the alert of `live` blames.
    pub fn of(live: LiveVerdict) -> Self {
        if live.host_stall_caveat() { Blame::Host } else { Blame::Network }
    }
}

/// The outage alert of `live` when the bad run has lasted `lasted_s` seconds: the headline it says
/// and its words. `None` for a verdict that names no failure (also `Unknown`): no outage alert.
pub fn outage(lang: Lang, live: LiveVerdict, lasted_s: u64) -> Option<(Headline, AlertText)> {
    if !live.failing() {
        return None;
    }
    let h = live_only::headline(live)?;
    let blame = Blame::of(live);
    let body = format!("{}\n{}\n{}", localized(lang, &h), blame_line(lang, blame), lasted(lang, lasted_s));
    Some((h, AlertText { title: title(lang, blame).into(), body }))
}

/// The recovery message after the alert that said `sent`.
pub fn recovery(lang: Lang, sent: &Headline) -> AlertText {
    let (title, head) = match lang {
        Lang::En => ("linkwatch: paths recovered", "All paths are healthy again. The alert was:"),
        Lang::Uk => ("linkwatch: шляхи відновилися", "Усі шляхи знову в нормі. Сповіщення було таке:"),
    };
    AlertText { title: title.into(), body: format!("{head} {}", localized(lang, sent)) }
}

fn title(lang: Lang, blame: Blame) -> &'static str {
    match (lang, blame) {
        (Lang::En, Blame::Network) => "linkwatch: network outage",
        (Lang::En, Blame::Host) => "linkwatch: measuring host stalled, network fault not confirmed",
        (Lang::Uk, Blame::Network) => "linkwatch: збій мережі",
        (Lang::Uk, Blame::Host) => "linkwatch: вимірювальний пристрій гальмував, збій мережі не підтверджено",
    }
}

fn blame_line(lang: Lang, blame: Blame) -> &'static str {
    match (lang, blame) {
        (Lang::En, Blame::Network) => "Blame: the network, likely. The measuring host ran on time; the report gives the final attribution.",
        (Lang::En, Blame::Host) => {
            "Blame: the measuring host, not the network. Its ticks started late or ran long, so the probes can have timed out on the host."
        }
        (Lang::Uk, Blame::Network) => "Імовірно, винна мережа. Вимірювальний пристрій працював вчасно; остаточний висновок дасть звіт.",
        (Lang::Uk, Blame::Host) => {
            "Винен вимірювальний пристрій, а не мережа. Його виміри починалися із запізненням або тривали задовго, тому проби могли не дочекатися відповіді через сам пристрій."
        }
    }
}

/// How long the bad run has lasted: seconds under 2 min, else whole minutes.
fn lasted(lang: Lang, lasted_s: u64) -> String {
    let (n, en, uk) = if lasted_s < 120 { (lasted_s, "s", "с") } else { (lasted_s / 60, "min", "хв") };
    match lang {
        Lang::En => format!("The outage has lasted {n} {en}."),
        Lang::Uk => format!("Збій триває вже {n} {uk}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Verdict;

    /// Each language names who is to blame in the title; a host stall never blames the network.
    #[test]
    fn the_alert_names_who_is_to_blame() {
        let rp = LiveVerdict::new(Verdict::RouterProblem, false);
        let stalled = LiveVerdict { host_stalled: true, ..rp };
        for lang in [Lang::En, Lang::Uk] {
            let (_, net) = outage(lang, rp, 60).expect("an alert");
            let (h, host) = outage(lang, stalled, 60).expect("an alert");
            assert_eq!(h.code, "live_host_stalled");
            assert_eq!(net.title, title(lang, Blame::Network));
            assert_eq!(host.title, title(lang, Blame::Host));
            assert!(host.body.contains(blame_line(lang, Blame::Host)), "{}", host.body);
            assert!(!host.body.contains(blame_line(lang, Blame::Network)), "{}", host.body);
            assert!(net.body.contains("60"), "{}", net.body);
        }
        assert!(outage(Lang::En, LiveVerdict::new(Verdict::Unknown, false), 60).is_none());
        assert!(outage(Lang::Uk, LiveVerdict::new(Verdict::AllOk, false), 60).is_none());
    }
}
