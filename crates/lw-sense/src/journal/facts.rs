//! A template hit as the events to store: the fact with typed fields only, and the `driver_reset`
//! host alert of a firmware restart or USB reset of a monitored interface.

use super::devices::Devices;
use super::limits::{REPEAT, REPEAT_KEYS};
use super::template::Hit;
use crate::model::{EventKind, HostAlertKind, LogFact, LogTemplate};
use std::collections::HashMap;

/// One window of [`REPEAT`]: the fact of a template and device, or the `driver_reset` alert of a
/// monitored interface. A USB crash writes a USB reset and a firmware restart: two facts, one alert.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Fact(LogTemplate, String),
    Alert(String),
}

/// The entry time (µs) of the last event of a key, and whether the key is a monitored interface.
#[derive(Debug, Clone, Copy)]
struct Seen {
    usec: u64,
    monitored: bool,
}

/// The facts of the hits; drops a repeat of the same key within [`REPEAT`] of its last event.
pub(super) struct Facts {
    devices: Devices,
    last: HashMap<Key, Seen>,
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
        // `usb 1-2:` names the USB core, not a driver: only the driver of the interface counts. A
        // word that names a monitored interface is not a driver either.
        let word = hit.driver.filter(|w| !usb && self.devices.find(None, Some(w)).is_none());
        let driver = known.and_then(|k| k.driver.clone()).or_else(|| word.map(str::to_string));
        let key = known.map(|k| k.name.clone()).or_else(|| driver.clone()).or_else(|| device.map(str::to_string)).unwrap_or_default();
        if !self.first_in_window(Key::Fact(hit.template, key), known.is_some(), usec) {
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
        let reset = matches!(hit.template, LogTemplate::FirmwareRestart | LogTemplate::UsbReset);
        let alert = fact.iface.clone().filter(|_| reset).map(|iface| {
            let what = if usb { "USB reset" } else { "firmware restart" };
            let by = fact.driver.as_deref().map_or(String::new(), |d| format!(", {d}"));
            (format!("{iface}: {what} (journal{by})"), iface)
        });
        out.push(EventKind::LogFact(fact));
        if let Some((detail, iface)) = alert
            && self.first_in_window(Key::Alert(iface.clone()), true, usec)
        {
            out.push(EventKind::host_alert(HostAlertKind::DriverReset, detail, Some(iface.as_str())));
        }
    }

    fn first_in_window(&mut self, key: Key, monitored: bool, usec: u64) -> bool {
        if !self.last.contains_key(&key) && self.last.len() >= REPEAT_KEYS {
            self.drop_oldest();
        }
        // A fixed window: the time is stored only when the event passes, so a key that repeats more
        // often than `REPEAT` (a crash loop) passes once each window (0474 r2 f2). An earlier
        // entry time (a clock step back) starts a new window.
        let window = u64::try_from(REPEAT.as_micros()).unwrap_or(u64::MAX);
        let repeat = self.last.get(&key).is_some_and(|before| usec >= before.usec && usec - before.usec < window);
        if !repeat {
            self.last.insert(key, Seen { usec, monitored });
        }
        !repeat
    }

    /// Drops the key with the oldest entry time. A key of a monitored interface goes only when all
    /// keys are such keys: a flood of other driver names cannot open its window again.
    fn drop_oldest(&mut self) {
        let oldest = self.last.iter().min_by_key(|(_, seen)| (seen.monitored, seen.usec)).map(|(key, _)| key.clone());
        if let Some(key) = oldest {
            self.last.remove(&key);
        }
    }
}
