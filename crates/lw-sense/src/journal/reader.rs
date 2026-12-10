//! The live tail of the journal files, with the allow-list filter, and the facts of its entries.

use super::devices::Devices;
use super::facts::Facts;
use super::limits::{BATCH, MAX_DECOMPRESSED_BYTES, MAX_OPEN_FILES, MAX_STEPS, QUEUE, WAIT, step_wait};
use super::paths::short;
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
    /// Entries of the allowed transport and units that the poll read.
    pub entries: usize,
    /// Library steps of the poll: each one can open and scan the journal files.
    pub steps: usize,
    /// The entry bound of the poll was reached: more entries wait in the journal files.
    pub full: bool,
    /// The last step read a full batch: more entries can wait in the journal files. A new reader
    /// starts at the tail, so the journal task opens one only after a poll that is not behind.
    pub behind: bool,
}

/// What one library step read.
struct Step {
    /// Entries of the files, before the filter.
    raw: usize,
    /// Entries that passed the filter.
    matched: usize,
    /// The step read nothing and returned before its wait ended: an object write before its
    /// header, or a file that the library cannot read.
    empty: bool,
}

/// The tail of the journal files from the time of [`Reader::open`].
pub struct Reader {
    live: LiveJournal,
    entries: LiveSubscription,
    /// Every entry, only to count what a step read: the library counts both subscriptions.
    raw: LiveSubscription,
    facts: Facts,
    /// The longest time of a poll (`WAIT`; a test can make it longer).
    pub(super) wait: Duration,
    /// The longest wait of one library step, as given to the library at open (a test can make it
    /// shorter: a scan that takes longer than its wait).
    pub(super) step: Duration,
    /// An entry that the library could not read was logged once.
    said_skipped: bool,
    /// Steps in a row that read a full batch (over polls).
    busy: usize,
    /// Steps in a row that returned at once with nothing (over polls).
    empty: usize,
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
        let failed = |e: SdJournalError| OpenError { why: not_seen(&e), error: anyhow::anyhow!(short(&e.to_string())) };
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
        let all = live.filter();
        let raw = live.subscribe(all).map_err(failed)?;
        Ok(Self {
            live,
            entries,
            raw,
            facts: Facts::new(Devices::new(root, ifaces)),
            wait,
            step: step_wait(wait),
            said_skipped: false,
            busy: 0,
            empty: 0,
        })
    }

    /// Reads the new entries in library steps of at most [`BATCH`] file entries, and ends after
    /// the step that read an allowed entry, after `WAIT`, or after [`MAX_STEPS`] steps. A step
    /// waits at most `WAIT / 4` for a change. A poll that read nothing takes `WAIT`, so the
    /// caller's loop does not spin. `full` is set after [`MAX_STEPS`] full steps in a row, also
    /// over more polls: the CPU budget before a pause. An error means the reader must open again.
    pub fn poll(&mut self) -> anyhow::Result<Polled> {
        let started = Instant::now();
        let mut out = Polled::default();
        for _ in 0..MAX_STEPS {
            let step = self.step(&mut out.events)?;
            out.steps += 1;
            out.entries += step.matched;
            self.busy = if step.raw >= BATCH { self.busy + 1 } else { 0 };
            self.empty = if step.empty { self.empty + 1 } else { 0 };
            if step.matched > 0 || started.elapsed() >= self.wait {
                break;
            }
            // A step that read nothing before its wait ended is not a wait. Once it can be an
            // object write before its header: step again after one step wait. Twice in a row it is
            // a file that the library cannot open and scans again at each step. The library backs
            // off one `poll_interval` then (`retry_backoff_requested`); this reader backs off the
            // rest of the poll: one scan a second, not four.
            let rest = self.wait.saturating_sub(started.elapsed());
            match self.empty {
                0 => {}
                1 => std::thread::sleep(self.step.min(rest)),
                _ => {
                    std::thread::sleep(rest);
                    break;
                }
            }
        }
        out.full = self.busy >= MAX_STEPS;
        if out.full {
            self.busy = 0;
        }
        Ok(out)
    }

    fn step(&mut self, out: &mut Vec<EventKind>) -> anyhow::Result<Step> {
        let started = Instant::now();
        self.live.poll_once().map_err(|e| anyhow::anyhow!(short(&e.to_string())))?;
        let elapsed = started.elapsed();
        let raw = std::iter::from_fn(|| self.raw.try_recv().ok()).count();
        let matched = self.drain(out)?;
        Ok(Step { raw, matched, empty: empty_step(elapsed, self.step, raw) })
    }

    /// The allowed entries of the last step: their count.
    fn drain(&mut self, out: &mut Vec<EventKind>) -> anyhow::Result<usize> {
        let mut matched = 0;
        let mut last_error = None;
        loop {
            let entry = match self.entries.try_recv() {
                Ok(entry) => entry,
                Err(TryRecvError::Empty) => return Ok(matched),
                Err(TryRecvError::Disconnected) => {
                    let cause = last_error.unwrap_or_else(|| "no cause given".to_string());
                    anyhow::bail!("the journal subscription closed: {cause}")
                }
            };
            // An entry the library could not read is skipped: one bad entry is not a stop.
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    let text = short(&e.to_string());
                    if !self.said_skipped {
                        tracing::warn!("journal entry skipped (logged once): {text}");
                        self.said_skipped = true;
                    }
                    last_error = Some(text);
                    continue;
                }
            };
            matched += 1;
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

/// A step that read `raw` file entries in `elapsed`, with the step wait `step`, read nothing and
/// returned before its wait ended: it is not a wait. A full scan of many files can take more than
/// half a step and is still not a wait (0474 r1 f1).
pub(super) fn empty_step(elapsed: Duration, step: Duration, raw: usize) -> bool {
    raw == 0 && elapsed < step
}

/// The allow-list as exact `_SYSTEMD_UNIT` values.
fn allowed_units(ifaces: &[&str]) -> Vec<String> {
    let per_iface = ifaces.iter().flat_map(|i| PER_IFACE.iter().map(move |p| format!("{p}{i}.service")));
    UNITS.iter().map(|u| u.to_string()).chain(per_iface).collect()
}

/// File I/O only, so a file that is cut while it is read cannot stop the process (no mmap).
fn config(wait: Duration) -> JournalConfig {
    let wait = step_wait(wait);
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
