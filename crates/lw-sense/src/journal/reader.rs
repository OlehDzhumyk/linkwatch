//! The live tail of the journal files, with the allow-list filter, and the facts of its entries.

use super::devices::Devices;
use super::facts::Facts;
use super::limits::{BATCH, MAX_DECOMPRESSED_BYTES, MAX_OPEN_FILES, QUEUE, STEPS_PER_POLL, WAIT};
use super::template::{self, Entry};
use crate::model::{EventKind, IfaceRole, LogNotSeen};
use sdjournal::{JournalConfig, LiveJournal, LiveQueueFullPolicy, LiveSubscription, MmapPolicy, SdJournalError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

/// The network services whose entries are read. Every other unit is dropped by the library filter.
const UNITS: [&str; 6] =
    ["NetworkManager.service", "wpa_supplicant.service", "iwd.service", "systemd-networkd.service", "dhcpcd.service", "dhclient.service"];

/// Template units that run one instance per interface: the instances of the monitored ones.
const PER_IFACE: [&str; 2] = ["wpa_supplicant@", "dhcpcd@"];

/// The journal could not be opened.
#[derive(Debug)]
pub struct OpenError {
    pub why: LogNotSeen,
    pub error: anyhow::Error,
}

/// What one poll gave.
#[derive(Debug, Default)]
pub struct Polled {
    pub events: Vec<EventKind>,
    /// The entry bound of the poll was reached: more entries wait in the journal files.
    pub full: bool,
}

/// The tail of the journal files from the time of [`Reader::open`].
pub struct Reader {
    live: LiveJournal,
    entries: LiveSubscription,
    facts: Facts,
    wait: Duration,
}

impl Reader {
    /// Opens `dirs` at their tail. `root` is `/` in use (sysfs of the monitored interfaces).
    pub fn open(dirs: &[PathBuf], root: &Path, ifaces: &[(String, IfaceRole)]) -> Result<Self, OpenError> {
        if !cfg!(target_os = "linux") {
            return Err(OpenError { why: LogNotSeen::NotLinux, error: anyhow::anyhow!("no systemd journal on this system") });
        }
        Self::open_dirs(dirs, root, ifaces, WAIT)
    }

    /// [`Reader::open`] on any system, with the wait of one step (short in tests).
    pub(super) fn open_dirs(dirs: &[PathBuf], root: &Path, ifaces: &[(String, IfaceRole)], wait: Duration) -> Result<Self, OpenError> {
        let failed = |e: SdJournalError| OpenError { why: not_seen(&e), error: e.into() };
        let mut live = LiveJournal::open_dirs_with_config(dirs, config(wait)).map_err(failed)?;
        let names: Vec<&str> = ifaces.iter().map(|(n, _)| n.as_str()).collect();
        let mut filter = live.filter();
        filter.or_group(|g| {
            g.match_exact("_TRANSPORT", b"kernel");
        });
        for unit in allowed_units(&names) {
            filter.or_group(|g| {
                g.match_exact("_SYSTEMD_UNIT", unit.as_bytes());
            });
        }
        let entries = live.subscribe(filter).map_err(failed)?;
        Ok(Self { live, entries, facts: Facts::new(Devices::new(root, ifaces)), wait })
    }

    /// Reads the new entries: at most [`STEPS_PER_POLL`] library steps of [`BATCH`] entries. A
    /// poll that is not full takes `WAIT`: the library step can return at once with nothing (a
    /// file it cannot read, a write of an entry the filter drops), and the caller polls in a loop.
    /// An error means the reader must open again.
    pub fn poll(&mut self) -> anyhow::Result<Polled> {
        let started = Instant::now();
        let mut out = Polled::default();
        for _ in 0..STEPS_PER_POLL {
            let delivered = self.live.poll_once()?;
            self.drain(&mut out.events)?;
            if delivered == 0 {
                std::thread::sleep(self.wait.saturating_sub(started.elapsed()));
                return Ok(out);
            }
        }
        out.full = true;
        Ok(out)
    }

    fn drain(&mut self, out: &mut Vec<EventKind>) -> anyhow::Result<()> {
        loop {
            let entry = match self.entries.try_recv() {
                Ok(entry) => entry,
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => anyhow::bail!("the journal subscription closed"),
            };
            // An entry the library could not read is skipped: one bad entry is not a stop.
            let Ok(entry) = entry else { continue };
            let text = |field| entry.get(field).and_then(|v| std::str::from_utf8(v).ok());
            let kernel = entry.get("_TRANSPORT") == Some(b"kernel".as_slice());
            // The filter matched the transport or the unit: only now is the message read.
            let Some(message) = text("MESSAGE") else { continue };
            if let Some(hit) = template::classify(Entry { kernel, message }) {
                self.facts.add(hit, text("_KERNEL_DEVICE"), entry.realtime_usec(), out);
            }
        }
    }
}

/// The allow-list as exact `_SYSTEMD_UNIT` values.
fn allowed_units(ifaces: &[&str]) -> Vec<String> {
    let per_iface = ifaces.iter().flat_map(|i| PER_IFACE.iter().map(move |p| format!("{p}{i}.service")));
    UNITS.iter().map(|u| u.to_string()).chain(per_iface).collect()
}

/// File I/O only, so a file that is cut while it is read cannot stop the process (no mmap).
fn config(wait: Duration) -> JournalConfig {
    JournalConfig {
        mmap_policy: MmapPolicy::Never,
        allow_mmap_online: false,
        max_open_files: MAX_OPEN_FILES,
        max_decompressed_bytes: MAX_DECOMPRESSED_BYTES,
        poll_interval: wait,
        live_channel_capacity: QUEUE,
        max_live_batch_entries: BATCH,
        live_queue_full_policy: LiveQueueFullPolicy::DropNewest,
        ..JournalConfig::default()
    }
}

pub(super) fn not_seen(e: &SdJournalError) -> LogNotSeen {
    match e {
        SdJournalError::PermissionDenied { .. } => LogNotSeen::Permission,
        SdJournalError::Io { source, .. } if source.kind() == std::io::ErrorKind::PermissionDenied => LogNotSeen::Permission,
        SdJournalError::NotFound => LogNotSeen::Missing,
        SdJournalError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => LogNotSeen::Missing,
        _ => LogNotSeen::Other,
    }
}
