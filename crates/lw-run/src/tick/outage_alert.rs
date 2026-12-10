//! The outage alert that follows the live verdict, and the gate the hold gives it.

use super::*;
use lw_core::verdict::Headline;
use lw_core::verdict::alert_text::{self, AlertText};
use lw_core::verdict::canary_health::CanaryHealth;
use lw_core::verdict::text::Lang;

/// Which outage alert the last tick may send ([`OverrunHold::alert_gate`]). The recovery message
/// has no gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AlertGate {
    /// The verdict can come from a host stall ([`OverrunHold::host_stalled`]): the alert names
    /// the host, not the network.
    HostStalled,
    /// The tick was on time, its class was evidence ([`TickClass::Evidence`]) and no settle
    /// window was open after it: the urgent alert may go. After a host stall it also needs the
    /// proof of the ticks on time ([`super::proof_gate::ProofGate::gate`], task 0371).
    Network,
    /// A late tick, a tick of our own activity, a good tick or a tick in a settle window: no
    /// outage alert goes (task 0343 D2). A late or own tick never sends the urgent alert.
    Closed,
}

/// What one tick of [`OutageAlert::decide`] sends: the message in the alert language, and the
/// same alert in every language for the web UI (task 0420).
pub(super) struct Fired {
    pub(super) msg: notify::AlertMsg,
    pub(super) entry: lw_live::AlertEntry,
}

/// The words of an alert in every language of the web UI.
fn words(of: impl Fn(Lang) -> AlertText) -> (lw_live::AlertWords, lw_live::AlertWords) {
    let w = |t: AlertText| lw_live::AlertWords { title: t.title, body: t.body };
    (w(of(Lang::En)), w(of(Lang::Uk)))
}

/// The outage alert. When the host ran late ([`AlertGate::HostStalled`]), the alert names the
/// host, not the network, and has its own key: the urgent alert that can follow it is not held
/// back by its cooldown. The words come from the live-only rule ([`alert_text::outage_with_canary`]):
/// the headline of the live verdict, who is to blame, how long, and the canary health mark (task
/// 0461): a mark that is not healthy blames no network. A layer of one path says that the router
/// itself is not excluded (ADR 0010).
fn outage_msg(
    live: LiveVerdict,
    lasted_s: u64,
    host_stalled: bool,
    canary: CanaryHealth,
    lang: Lang,
    at: Time,
) -> Option<(Headline, Fired)> {
    // The gate decides the blame: the stall mark of the text is the gate of this alert.
    let live = LiveVerdict { host_stalled, ..live };
    let v_str = live.verdict.as_str();
    let (h, text) = alert_text::outage_with_canary(lang, live, lasted_s, canary)?;
    let (en, uk) = words(|l| alert_text::outage_with_canary(l, live, lasted_s, canary).map_or_else(|| text.clone(), |(_, t)| t));
    let kind = if host_stalled { lw_live::AlertKind::HostStalled } else { lw_live::AlertKind::Network };
    let key = if host_stalled { format!("outage:{v_str}:host_stalled") } else { format!("outage:{v_str}") };
    let msg = notify::AlertMsg { key, title: text.title, body: text.body, urgent: !host_stalled };
    let entry = lw_live::AlertEntry { at, kind, verdict: live.verdict, en, uk, canary: canary.stored() };
    Some((h, Fired { msg, entry }))
}

type Time = chrono::DateTime<chrono::Utc>;

/// The language of the alert text for `[alerts] lang`.
pub(super) fn lang_of(lang: crate::config::AlertLang) -> Lang {
    match lang {
        crate::config::AlertLang::En => Lang::En,
        crate::config::AlertLang::Uk => Lang::Uk,
    }
}

/// The outage alert that is still open (sent, no recovery yet).
#[derive(Default)]
pub(super) struct OutageAlert {
    /// The headline of the open alert; the recovery names it.
    sent: Option<Headline>,
    /// The open alert named a host stall. An outage that goes on after the stall mark cleared
    /// still gets the urgent alert.
    as_stall: bool,
    /// The language of the alert text (`[alerts] lang`, task 0420).
    lang: Lang,
}

impl OutageAlert {
    /// No alert open; the text in `lang`.
    pub(super) fn new(lang: Lang) -> Self {
        Self { lang, ..Self::default() }
    }

    /// The outage alert once a bad run lasted `min_outage_s` since `since`
    /// ([`VerdictTrack::outage_since`]: across layer changes, task 0362) and the gate lets it go,
    /// and the recovery message when the paths are healthy again. `canary`: the mark of the outage
    /// ([`VerdictTrack::step`], task 0461).
    pub(super) fn fire(
        &mut self,
        live: LiveVerdict,
        since: Time,
        gate: AlertGate,
        at: Time,
        min_outage_s: u64,
        canary: CanaryHealth,
    ) -> Option<Fired> {
        let host_stalled = gate == AlertGate::HostStalled;
        // SinglePath is only returned when the single comparable path is failing.
        let is_bad = live.failing();
        let open = self.sent.is_some() && !(self.as_stall && !host_stalled);
        let long = (at - since).num_seconds() >= min_outage_s as i64;
        if is_bad && !open && long && gate != AlertGate::Closed {
            // The real length of the bad run, not the limit: after a long host stall and the
            // proof gate the urgent alert names the whole outage (review 0420 f1).
            let lasted_s = u64::try_from((at - since).num_seconds()).unwrap_or(0);
            let (h, fired) = outage_msg(live, lasted_s, host_stalled, canary, self.lang, at)?;
            self.sent = Some(h);
            self.as_stall = host_stalled;
            return Some(fired);
        }
        if live.verdict != Verdict::AllOk {
            return None;
        }
        let prev = self.sent.take()?;
        let text = alert_text::recovery(self.lang, &prev);
        let (en, uk) = words(|l| alert_text::recovery(l, &prev));
        let msg = notify::AlertMsg { key: "outage:recovery".into(), title: text.title, body: text.body, urgent: false };
        let entry = lw_live::AlertEntry { at, kind: lw_live::AlertKind::Recovery, verdict: Verdict::AllOk, en, uk, canary: None };
        Some(Fired { msg, entry })
    }

    /// [`OutageAlert::fire`] without the web entry and with no canary input (unknown, as the tick
    /// track has with no readiness): the message only (the test oracles).
    #[cfg(test)]
    pub(super) fn decide(
        &mut self,
        live: LiveVerdict,
        since: Time,
        gate: AlertGate,
        at: Time,
        min_outage_s: u64,
    ) -> Option<notify::AlertMsg> {
        self.fire(live, since, gate, at, min_outage_s, CanaryHealth::Unknown).map(|f| f.msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};
    use lw_core::verdict::{Basis, Counts, text};

    const U: CanaryHealth = CanaryHealth::Unknown;

    /// Task 0420: the alert says the headline of its live verdict in the alert language (the
    /// words of `Basis::headline` for the same live verdict), never the code of the layer.
    #[test]
    fn the_outage_alert_says_the_headline_in_its_language() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let wifi = LiveVerdict::new(Verdict::WifiProblem, false);
        let basis = Basis { layer: None, counts: Counts::default() };
        for lang in [Lang::En, Lang::Uk] {
            let mut alert = OutageAlert::new(lang);
            let fired = alert.fire(wifi, t0, AlertGate::Network, t0 + Duration::seconds(60), 30, U).expect("an outage alert");
            let msg = &fired.msg;
            let sentence = text::localized(lang, &basis.headline(Some(wifi)));
            assert!(msg.body.contains(&sentence), "{lang:?}: {}", msg.body);
            assert!(!format!("{} {}", msg.title, msg.body).contains("wifi_problem"), "{lang:?}: {} {}", msg.title, msg.body);
            // The blame and the title of the network alert; the web UI shows the same decided alert.
            let (_, words) = alert_text::outage_with_canary(lang, wifi, 60, U).expect("words: the run lasted 60 s");
            assert_eq!((&msg.title, &msg.body), (&words.title, &words.body));
            let web = if lang == Lang::En { &fired.entry.en } else { &fired.entry.uk };
            assert_eq!((&web.title, &web.body), (&msg.title, &msg.body));
            assert_eq!(fired.entry.kind, lw_live::AlertKind::Network);
            // The recovery names the sentence of the alert, in the same language.
            let ok = LiveVerdict::new(Verdict::AllOk, false);
            let rec = alert.fire(ok, t0, AlertGate::Network, t0 + Duration::seconds(70), 30, U).expect("the recovery");
            assert!(rec.msg.body.contains(&sentence), "{lang:?}: {}", rec.msg.body);
            assert_eq!(rec.entry.kind, lw_live::AlertKind::Recovery);
        }
    }

    /// Task 0420 hard cases: a host stall names the host in each language with its own key and no
    /// urgency; a layer change while the alert is open sends nothing; `Unknown` sends nothing.
    #[test]
    fn a_host_stall_names_the_host_and_an_open_alert_is_not_sent_again() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let at = |s| t0 + Duration::seconds(s);
        let rp = LiveVerdict::new(Verdict::RouterProblem, false);
        for lang in [Lang::En, Lang::Uk] {
            let mut alert = OutageAlert::new(lang);
            let stall = alert.fire(rp, t0, AlertGate::HostStalled, at(60), 30, U).expect("the stall alert");
            assert_eq!((stall.msg.key.as_str(), stall.msg.urgent), ("outage:router_problem:host_stalled", false));
            let stalled = LiveVerdict { host_stalled: true, ..rp };
            assert_eq!(stall.msg.title, alert_text::outage(lang, stalled, 30).expect("words").1.title);
            assert_eq!(stall.entry.kind, lw_live::AlertKind::HostStalled);
            // After the proof gate: the urgent network alert (task 0371).
            // A 10 min host stall, then the proof gate: the urgent alert names the whole run, not
            // the 30 s limit (review 0420 f1).
            let urgent = alert.fire(rp, t0, AlertGate::Network, at(600), 30, U).expect("the urgent alert");
            assert_eq!((urgent.msg.key.as_str(), urgent.msg.urgent), ("outage:router_problem", true));
            let ten_min = if lang == Lang::En { "10 min" } else { "10 хв" };
            assert!(urgent.msg.body.contains(ten_min) && !urgent.msg.body.contains("30"), "{lang:?}: {}", urgent.msg.body);
            let line = LiveVerdict::new(Verdict::LineProblem, false);
            assert!(alert.fire(line, t0, AlertGate::Network, at(601), 30, U).is_none(), "the open alert is not sent again");
        }
        let unknown = LiveVerdict::new(Verdict::Unknown, false);
        assert!(OutageAlert::default().fire(unknown, t0, AlertGate::Network, at(60), 30, U).is_none());
    }

    #[test]
    fn a_live_layer_of_one_path_says_that_the_router_is_not_excluded() {
        // Task 0300 (ADR 0010): the alert of one path has the caveat of the headline.
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let caveat = lw_core::verdict::ROUTER_NOT_EXCLUDED;
        let rows = [
            (Verdict::LineProblem, true, true),
            (Verdict::Dns, true, true),
            (Verdict::LineProblem, false, false),
            (Verdict::SinglePath, true, false),
            (Verdict::WifiProblem, true, false),
        ];
        for (verdict, one_path, says) in rows {
            let live = LiveVerdict::new(verdict, one_path);
            let msg =
                OutageAlert::default().fire(live, t0, AlertGate::Network, t0 + Duration::seconds(60), 30, U).expect("an outage alert").msg;
            assert_eq!(msg.body.contains(caveat), says, "{live:?}: {}", msg.body);
        }
    }

    /// Task 0343 D2: a closed gate sends no outage alert, but the recovery still goes.
    #[test]
    fn a_closed_gate_sends_no_outage_alert_and_keeps_the_recovery() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let rp = LiveVerdict::new(Verdict::RouterProblem, false);
        let ok = LiveVerdict::new(Verdict::AllOk, false);
        let mut alert = OutageAlert::default();
        assert!(alert.fire(rp, t0, AlertGate::Closed, t0 + Duration::seconds(60), 10, U).is_none());
        let sent = alert.fire(rp, t0, AlertGate::Network, t0 + Duration::seconds(61), 10, U).expect("the urgent alert");
        assert!(sent.msg.urgent);
        let rec = alert.fire(ok, t0, AlertGate::Closed, t0 + Duration::seconds(62), 10, U).expect("the recovery");
        assert_eq!(rec.msg.key, "outage:recovery");
    }
}
