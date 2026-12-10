//! The words of the outage alert (task 0420): the headline of the live verdict
//! ([`live_only::headline`]), who is to blame and how sure, and how long the outage lasted, in
//! one language. The run sends them to ntfy (when alerts are on) and to the web UI (always).
//!
//! The title is short (ntfy shows it in one line; the notifier cuts it at 180 characters): it
//! names who is to blame. The sentence and the details go in the body.

use super::canary_health::{CanaryHealth, Reason};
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

/// [`outage`] with the canary health mark of the outage (task 0435; the run gives it, task 0461).
///
/// - `NotHealthy`: the alert says "canary not healthy" with the reason and who is to blame: nobody
///   can be named. It has no layer sentence and no network blame in either language: the measuring
///   host cannot tell its own fault from a network fault now. The alert of a host stall
///   ([`Blame::Host`]) keeps its words, which already name the host and not the network, and adds
///   the canary line.
/// - `Healthy`: the words of [`outage`] and the line "canary healthy".
/// - `Unknown`: the words of [`outage`] and the line "canary health unknown".
///
/// The returned [`Headline`] is the live headline in every case: the recovery message names it.
pub fn outage_with_canary(lang: Lang, live: LiveVerdict, lasted_s: u64, canary: CanaryHealth) -> Option<(Headline, AlertText)> {
    let (h, text) = outage(lang, live, lasted_s)?;
    let text = match canary {
        CanaryHealth::NotHealthy(reason) if Blame::of(live) == Blame::Host => {
            AlertText { body: format!("{}\n{}", text.body, not_healthy_line(lang, reason)), ..text }
        }
        CanaryHealth::NotHealthy(reason) => AlertText {
            title: canary_title(lang).into(),
            body: format!("{}\n{}\n{}", not_healthy_line(lang, reason), no_blame_line(lang), lasted(lang, lasted_s)),
        },
        CanaryHealth::Healthy => AlertText { body: format!("{}\n{}", text.body, canary_line(lang, CanaryHealth::Healthy)), ..text },
        CanaryHealth::Unknown => AlertText { body: format!("{}\n{}", text.body, canary_line(lang, CanaryHealth::Unknown)), ..text },
    };
    Some((h, text))
}

fn canary_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "linkwatch: canary not healthy, no one is blamed",
        Lang::Uk => "linkwatch: канарка не в нормі, нікого не звинувачуємо",
    }
}

/// "Canary not healthy ({reason})." The canary is the measuring host.
fn not_healthy_line(lang: Lang, reason: Reason) -> String {
    let why = match (lang, reason) {
        (Lang::En, Reason::ReadinessNoGo) => "the readiness check at the start said NO-GO",
        (Lang::En, Reason::HostStalled) => "the measuring host ran late or long",
        (Lang::En, Reason::HostAlert) => "a host alert is near this time",
        (Lang::En, Reason::ObserverPolluted) => "the observer trust of the session is polluted",
        (Lang::Uk, Reason::ReadinessNoGo) => "перевірка готовності на старті дала NO-GO",
        (Lang::Uk, Reason::HostStalled) => "вимірювальний пристрій запізнився або працював надто довго",
        (Lang::Uk, Reason::HostAlert) => "поблизу цього часу було сповіщення про стан пристрою",
        (Lang::Uk, Reason::ObserverPolluted) => "довіра до спостерігача в цьому сеансі: «Забруднено»",
    };
    match lang {
        Lang::En => format!("Canary (the measuring host) not healthy: {why}."),
        Lang::Uk => format!("Канарка (вимірювальний пристрій) не в нормі: {why}."),
    }
}

fn no_blame_line(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Blame: none. linkwatch cannot tell a network fault from a fault of the host now; the report may say more.",
        Lang::Uk => "Винного не названо. linkwatch зараз не відрізнить збій мережі від збою самого пристрою; звіт може сказати більше.",
    }
}

fn canary_line(lang: Lang, health: CanaryHealth) -> &'static str {
    match (lang, health) {
        (Lang::En, CanaryHealth::Healthy) => "Canary healthy.",
        (Lang::Uk, CanaryHealth::Healthy) => "Канарка в нормі.",
        (Lang::En, _) => "Canary health unknown.",
        (Lang::Uk, _) => "Стан канарки невідомий.",
    }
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

    /// Task 0435: a not healthy canary says so with the reason and blames no network, in each
    /// language; a healthy canary keeps the answer of the live verdict and says "canary healthy".
    #[test]
    fn the_alert_says_the_canary_health_and_blames_no_network_when_it_is_not_healthy() {
        let wifi = LiveVerdict::new(Verdict::WifiProblem, false);
        for lang in [Lang::En, Lang::Uk] {
            let (h, plain) = outage(lang, wifi, 60).expect("an alert");
            let sentence = localized(lang, &h);
            let reasons = [Reason::ReadinessNoGo, Reason::HostStalled, Reason::HostAlert, Reason::ObserverPolluted];
            for reason in reasons {
                let (_, bad) = outage_with_canary(lang, wifi, 60, CanaryHealth::NotHealthy(reason)).expect("an alert");
                let all = format!("{} {}", bad.title, bad.body);
                assert!(bad.body.contains(&not_healthy_line(lang, reason)), "{lang:?}: {}", bad.body);
                assert_eq!(bad.title, canary_title(lang));
                assert!(!all.contains(&sentence), "no layer sentence: {all}");
                assert!(!all.contains(blame_line(lang, Blame::Network)) && !all.contains(title(lang, Blame::Network)), "{all}");
                assert!(!all.contains("wifi_problem") && bad.body.contains("60"), "{all}");
            }
            let (_, ok) = outage_with_canary(lang, wifi, 60, CanaryHealth::Healthy).expect("an alert");
            assert!(ok.body.starts_with(&plain.body) && ok.body.ends_with(canary_line(lang, CanaryHealth::Healthy)), "{}", ok.body);
            assert_eq!(ok.title, plain.title);
            let (_, unknown) = outage_with_canary(lang, wifi, 60, CanaryHealth::Unknown).expect("an alert");
            assert!(unknown.body.ends_with(canary_line(lang, CanaryHealth::Unknown)), "{}", unknown.body);
            assert_ne!(canary_line(lang, CanaryHealth::Healthy), canary_line(lang, CanaryHealth::Unknown));
        }
        // Task 0461: the alert of a host stall keeps its host words and adds the canary line.
        let stalled = LiveVerdict { host_stalled: true, ..wifi };
        for lang in [Lang::En, Lang::Uk] {
            let (_, host) = outage(lang, stalled, 60).expect("an alert");
            let (_, bad) = outage_with_canary(lang, stalled, 60, CanaryHealth::NotHealthy(Reason::HostStalled)).expect("an alert");
            assert_eq!(bad.title, title(lang, Blame::Host));
            assert_eq!(bad.body, format!("{}\n{}", host.body, not_healthy_line(lang, Reason::HostStalled)));
            assert!(!bad.body.contains(blame_line(lang, Blame::Network)), "{}", bad.body);
        }
        // No failure, no alert, whatever the mark.
        let ok = LiveVerdict::new(Verdict::AllOk, false);
        assert!(outage_with_canary(Lang::En, ok, 60, CanaryHealth::NotHealthy(Reason::HostAlert)).is_none());
    }
}
