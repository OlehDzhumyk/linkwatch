//! Helpers of [`EventKind`].

use super::EventKind;

impl EventKind {
    /// The event as a poll saw it: the change came after `last_poll` (the previous poll) and up to
    /// the event time. Sets `not_before` of a roam, a reconnect or a channel change; other events
    /// stay as they are. The analysis matches such an event by its window, not by one instant.
    pub fn seen_by_poll(mut self, last_poll: Option<chrono::DateTime<chrono::Utc>>) -> Self {
        if let EventKind::Roam { not_before, .. } | EventKind::Reconnect { not_before, .. } | EventKind::ChannelChange { not_before, .. } =
            &mut self
        {
            *not_before = last_poll;
        }
        self
    }

    /// The time span in which the change of the event happened: from `not_before` (a poll saw it)
    /// or from the event time `at`, to `at`.
    pub fn span(&self, at: chrono::DateTime<chrono::Utc>) -> (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>) {
        let nb = match self {
            EventKind::Roam { not_before, .. } | EventKind::Reconnect { not_before, .. } | EventKind::ChannelChange { not_before, .. } => {
                *not_before
            }
            _ => None,
        };
        (nb.filter(|t| *t < at).unwrap_or(at), at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poll_gives_a_window_and_an_old_record_loads() {
        let t = |s: i64| chrono::DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap_or_default();
        let roam = EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: None };
        assert_eq!(roam.span(t(30)), (t(30), t(30)), "the listener: the exact time");
        let polled = roam.seen_by_poll(Some(t(0)));
        assert_eq!(polled.span(t(30)), (t(0), t(30)), "the poll: from the last poll");
        assert_eq!(polled.seen_by_poll(Some(t(40))).span(t(30)), (t(30), t(30)), "a start after the event time is not used");
        let old: EventKind = serde_json::from_str(r#"{"kind":"roam","iface":"wlo1","to_bssid":"02:00:00:00:00:02"}"#).unwrap();
        assert_eq!(old.span(t(5)), (t(5), t(5)), "an old session has no window");
        let json = serde_json::to_string(&EventKind::SuspendGap { secs: 1.0 }.seen_by_poll(Some(t(0)))).unwrap();
        assert!(!json.contains("not_before"), "{json}");
        let json = serde_json::to_string(&EventKind::Reconnect { iface: "wlo1".into(), bssid: None, not_before: Some(t(0)) }).unwrap();
        assert!(json.contains(r#""not_before":"#), "{json}");
    }
}
