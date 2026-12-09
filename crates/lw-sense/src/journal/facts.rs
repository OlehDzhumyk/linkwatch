//! A template hit as the events to store: the fact with typed fields only, and the `driver_reset`
//! host alert of a firmware restart or USB reset of a monitored interface.

use super::devices::Devices;
use super::limits::{REPEAT, REPEAT_KEYS};
use super::template::Hit;
use crate::model::{EventKind, HostAlertKind, LogFact, LogTemplate};
use std::collections::HashMap;

/// The facts of the hits; drops a repeat of the same template and device within [`REPEAT`].
pub(super) struct Facts {
    devices: Devices,
    /// The entry time (µs) of the last fact of each template and device.
    last: HashMap<(LogTemplate, String), u64>,
}

impl Facts {
    pub(super) fn new(devices: Devices) -> Self {
        Self { devices, last: HashMap::new() }
    }

    /// Adds the events of one hit at the entry time `usec` to `out`.
    pub(super) fn add(&mut self, hit: Hit<'_>, device: Option<&str>, usec: u64, out: &mut Vec<EventKind>) {
        self.devices.refresh();
        let found = self.devices.find(device, hit.iface).cloned();
        let known = found.as_ref();
        let usb = matches!(hit.template, LogTemplate::UsbDisconnect | LogTemplate::UsbReset);
        // `usb 1-2:` names the USB core, not a driver: only the driver of the interface counts.
        let driver = known.and_then(|k| k.driver.clone()).or_else(|| (!usb).then(|| hit.driver.map(str::to_string)).flatten());
        let key = known.map(|k| k.name.clone()).or_else(|| driver.clone()).or_else(|| device.map(str::to_string)).unwrap_or_default();
        if !self.first_in_window(hit.template, key, usec) {
            return;
        }
        let fact = LogFact {
            at: chrono::DateTime::from_timestamp_micros(i64::try_from(usec).unwrap_or(i64::MAX)),
            driver,
            iface: known.map(|k| k.name.clone()),
            role: known.map(|k| k.role),
            reason_code: hit.reason_code,
            ..LogFact::new(hit.template)
        };
        if let (Some(iface), true) = (&fact.iface, matches!(hit.template, LogTemplate::FirmwareRestart | LogTemplate::UsbReset)) {
            let what = if usb { "USB reset" } else { "firmware restart" };
            let by = fact.driver.as_deref().map_or(String::new(), |d| format!(", {d}"));
            let detail = format!("{iface}: {what} (journal{by})");
            out.push(EventKind::LogFact(fact.clone()));
            out.push(EventKind::host_alert(HostAlertKind::DriverReset, detail, Some(iface)));
            return;
        }
        out.push(EventKind::LogFact(fact));
    }

    fn first_in_window(&mut self, template: LogTemplate, key: String, usec: u64) -> bool {
        if self.last.len() >= REPEAT_KEYS {
            self.last.clear();
        }
        let window = u64::try_from(REPEAT.as_micros()).unwrap_or(u64::MAX);
        match self.last.insert((template, key), usec) {
            Some(before) => usec.saturating_sub(before) >= window || usec < before,
            None => true,
        }
    }
}
