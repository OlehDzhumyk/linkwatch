//! The ntfy push of a host (advisor) alert: its words and its repeat rule (task 0521).

use crate::model::{EventKind, HostAlertKind, Msg, Record, Stream, msg};
use crate::{host, notify, store};
use lw_core::verdict::text::Lang;
use std::collections::HashSet;
use std::path::Path;

/// The pushes that the session already has: one key each (no language in it). A condition tells the
/// user once per session and edge, as the latch of the host monitor does inside one run. A restart
/// of the service (upgrade, crash, reboot) starts a new monitor, so it reads the answer from the
/// events of the session: they are on disk already and say what the user was told (task 0521).
/// Only the keys of host alerts are here, so no network outage alert can be held back by it.
#[derive(Debug, Default)]
pub(super) struct Told(HashSet<String>);

impl Told {
    /// What the session in `dir` told before this run; nothing for no session.
    pub(super) fn from_session(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else { return Self::default() };
        let keys = store::read::iter(dir, Stream::Events)
            .filter_map(|env| match env.rec {
                Record::Event(ev) => push_of(&ev).map(|p| p.key()),
                _ => None,
            })
            .collect();
        Self(keys)
    }

    /// True the first time `key` is seen in the session.
    fn first(&mut self, key: &str) -> bool {
        self.0.insert(key.to_string())
    }
}

/// A host condition that sends a push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cond {
    WifiPowerSave,
    ClockUnsynced,
}

/// A start of the condition, or its clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Start,
    Cleared,
}

impl Cond {
    /// The code in brackets in the title: the stable name of the condition.
    const fn code(self) -> &'static str {
        match self {
            Self::WifiPowerSave => "wifi_power_save",
            Self::ClockUnsynced => "clock_unsynced",
        }
    }
}

/// One push: what happened, to which interface, and where it came from.
struct Push<'a> {
    cond: Cond,
    edge: Edge,
    iface: Option<&'a str>,
}

impl Push<'_> {
    /// One key per condition, edge and interface; no language in it, so the notifier cooldown and
    /// [`Told`] both see one push.
    fn key(&self) -> String {
        let iface = self.iface.unwrap_or("-");
        match self.edge {
            Edge::Start => format!("advisor:{}:{iface}", self.cond.code()),
            Edge::Cleared => format!("advisor:{}:cleared:{iface}", self.cond.code()),
        }
    }

    /// The title and the body as message codes: English text in the `Msg`, Ukrainian in [`uk`].
    fn words(&self) -> (Msg, Msg) {
        let iface = self.iface.unwrap_or("-");
        match (self.cond, self.edge) {
            (Cond::ClockUnsynced, Edge::Start) => (
                msg!("host_push.clock_unsynced.start.title", "Clock lost NTP sync"),
                msg!(
                    "host_push.clock_unsynced.start.body",
                    "The clock lost NTP synchronization. It spoils the compare with other devices and the match with router logs."
                ),
            ),
            (Cond::ClockUnsynced, Edge::Cleared) => (
                msg!("host_push.clock_unsynced.cleared.title", "Clock is in sync again"),
                msg!("host_push.clock_unsynced.cleared.body", "The clock is synchronized with NTP again."),
            ),
            (Cond::WifiPowerSave, Edge::Start) => (
                msg!("host_push.wifi_power_save.start.title", "Wi-Fi power save is on"),
                msg!(
                    "host_push.wifi_power_save.start.body",
                    "{iface}: Wi-Fi power save is on. It spoils latency numbers: it can double RTT and add jitter.",
                    iface = iface
                ),
            ),
            (Cond::WifiPowerSave, Edge::Cleared) => (
                msg!("host_push.wifi_power_save.cleared.title", "Wi-Fi power save is off"),
                msg!("host_push.wifi_power_save.cleared.body", "{iface}: Wi-Fi power save is off again.", iface = iface),
            ),
        }
    }

    /// The push message: words in `lang`, the code of the condition in brackets after the title.
    fn message(&self, lang: Lang) -> notify::AlertMsg {
        let (title, body) = self.words();
        let say = |m: &Msg| if lang == Lang::Uk { uk(m) } else { m.text.clone() };
        notify::AlertMsg { key: self.key(), title: format!("{} [{}]", say(&title), self.cond.code()), body: say(&body), urgent: false }
    }
}

/// The Ukrainian text of a message of [`Push::words`]; a code without one says its English text.
fn uk(m: &Msg) -> String {
    let iface = m.args.get("iface").map_or("-", String::as_str);
    match m.code.as_str() {
        "host_push.clock_unsynced.start.title" => "Годинник втратив синхронізацію".into(),
        "host_push.clock_unsynced.start.body" => {
            "Годинник втратив синхронізацію з NTP. Це псує порівняння з іншими пристроями та зіставлення з журналами роутера.".into()
        }
        "host_push.clock_unsynced.cleared.title" => "Годинник знову синхронізовано".into(),
        "host_push.clock_unsynced.cleared.body" => "Годинник знову синхронізовано з NTP.".into(),
        "host_push.wifi_power_save.start.title" => "Енергозбереження Wi-Fi увімкнено".into(),
        "host_push.wifi_power_save.start.body" => {
            format!("{iface}: енергозбереження Wi-Fi увімкнено. Це псує виміри затримки: RTT може подвоїтися, а джиттер зрости.")
        }
        "host_push.wifi_power_save.cleared.title" => "Енергозбереження Wi-Fi вимкнено".into(),
        "host_push.wifi_power_save.cleared.body" => format!("{iface}: енергозбереження Wi-Fi знову вимкнено."),
        _ => m.text.clone(),
    }
}

/// The push that an event of the host loop asks for. Only the two conditions of the advisor push.
fn push_of(ev: &EventKind) -> Option<Push<'_>> {
    match ev {
        EventKind::HostAlert { alert, iface, .. } => {
            let cond = match alert {
                HostAlertKind::WifiPowerSave => Cond::WifiPowerSave,
                HostAlertKind::ClockUnsynced => Cond::ClockUnsynced,
                _ => return None,
            };
            Some(Push { cond, edge: Edge::Start, iface: iface.as_deref() })
        }
        EventKind::Note { text } => {
            let rest = text.strip_prefix(host::ADVISOR_CLEARED_PREFIX)?;
            match rest.split_whitespace().next()? {
                "clock_unsynced" => Some(Push { cond: Cond::ClockUnsynced, edge: Edge::Cleared, iface: None }),
                "wifi_power_save" => {
                    let iface = rest.strip_prefix("wifi_power_save cleared on ")?.split(':').next()?;
                    Some(Push { cond: Cond::WifiPowerSave, edge: Edge::Cleared, iface: Some(iface) })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// The pushes for the new `events` of the host loop, in the alert language `lang`.
/// A push that the session told before is left out.
pub(super) fn pushes(events: &[EventKind], lang: Lang, told: &mut Told) -> Vec<notify::AlertMsg> {
    events.iter().filter_map(push_of).filter(|p| told.first(&p.key())).map(|p| p.message(lang)).collect()
}

#[cfg(test)]
#[path = "tests/host_push.rs"]
mod tests;
