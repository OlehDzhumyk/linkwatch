//! The note that reports a cleared advisor condition: its text and the parser of this text, in one
//! place. The push of the clear and the push memory of a session read the stored note back
//! (`lw-run`, `host_push`), so a stored text must parse in each later version (task 0598).

use crate::model::EventKind;

/// The start of each such note.
const PREFIX: &str = "advisor: ";
const CLOCK_UNSYNCED: &str = "clock_unsynced cleared: NTP synchronized again";
const WIFI_POWER_SAVE: (&str, &str) = ("wifi_power_save cleared on ", ": power_save is off again");

/// An advisor condition that is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleared<'a> {
    ClockUnsynced,
    WifiPowerSave { iface: &'a str },
}

impl<'a> Cleared<'a> {
    /// The event to store.
    pub fn note(self) -> EventKind {
        let text = match self {
            Self::ClockUnsynced => format!("{PREFIX}{CLOCK_UNSYNCED}"),
            Self::WifiPowerSave { iface } => format!("{PREFIX}{}{iface}{}", WIFI_POWER_SAVE.0, WIFI_POWER_SAVE.1),
        };
        EventKind::Note { text }
    }

    /// What the text of a note reports; `None` for any other note.
    pub fn parse(text: &'a str) -> Option<Self> {
        let rest = text.strip_prefix(PREFIX)?;
        if rest == CLOCK_UNSYNCED {
            return Some(Self::ClockUnsynced);
        }
        let iface = rest.strip_prefix(WIFI_POWER_SAVE.0)?.strip_suffix(WIFI_POWER_SAVE.1)?;
        Some(Self::WifiPowerSave { iface })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts are stored since 0.10.0: a change here breaks the reading of old sessions.
    #[test]
    fn each_note_has_its_stored_text_and_parses_back() {
        let rows = [
            (Cleared::ClockUnsynced, "advisor: clock_unsynced cleared: NTP synchronized again"),
            (Cleared::WifiPowerSave { iface: "wlo1" }, "advisor: wifi_power_save cleared on wlo1: power_save is off again"),
        ];
        for (cleared, text) in rows {
            assert_eq!(cleared.note(), EventKind::Note { text: text.into() });
            assert_eq!(Cleared::parse(text), Some(cleared), "{text}");
        }
        for other in ["", "advisor: ", "clock_unsynced cleared: NTP synchronized again", "advisor: disk cleared: it has space"] {
            assert_eq!(Cleared::parse(other), None, "{other:?}");
        }
    }
}
