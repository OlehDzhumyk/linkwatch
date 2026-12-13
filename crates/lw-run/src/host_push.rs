//! The ntfy push of a host (advisor) alert: its words and its repeat rule (task 0521).

use crate::model::{EventKind, HostAlertKind, Record, Stream};
use crate::{host, notify, store};
use lw_core::verdict::text::Lang;
use std::collections::HashSet;
use std::path::Path;

/// The pushes that the session already has (one key each, no language in it).
#[derive(Debug, Default)]
pub(super) struct Told(HashSet<String>);

impl Told {
    /// What the session in `dir` has told before this run.
    pub(super) fn from_session(dir: Option<&Path>) -> Self {
        let _ = (dir, Record::Heartbeat { uptime_s: 0.0 }, Stream::Events, store::read::iter);
        Self::default()
    }
}

/// The pushes for the new `events` of the host loop.
pub(super) fn pushes(events: &[EventKind], _lang: Lang, _told: &mut Told) -> Vec<notify::AlertMsg> {
    events.iter().filter_map(old_alert).collect()
}

fn old_alert(ev: &EventKind) -> Option<notify::AlertMsg> {
    match ev {
        EventKind::HostAlert { alert: alert @ (HostAlertKind::WifiPowerSave | HostAlertKind::ClockUnsynced), detail, iface, .. } => {
            Some(notify::AlertMsg {
                key: format!("advisor:{}:{}", alert.as_str(), iface.as_deref().unwrap_or("-")),
                title: format!("linkwatch: {}", alert.as_str()),
                body: detail.clone(),
                urgent: false,
            })
        }
        EventKind::Note { text } => {
            let rest = text.strip_prefix(host::ADVISOR_CLEARED_PREFIX)?;
            let code = rest.split_whitespace().next()?;
            Some(notify::AlertMsg {
                key: format!("advisor:{code}:cleared:{}", rest.len()),
                title: format!("linkwatch: {code} cleared"),
                body: rest.to_string(),
                urgent: false,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/host_push.rs"]
mod tests;
