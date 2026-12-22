//! The systemd journal reader (task 0423): kernel transport and an allow-list of network units,
//! template hits only. Evidence level `diagnose`: the service reads the journal only with the
//! group `systemd-journal` (a unit drop-in, docs/INSTALL.md). Pure Rust (`sdjournal`), no
//! `journalctl`, no `/dev/kmsg`: `ProtectKernelLogs=yes` and `PrivateDevices=yes` stay.
//!
//! Redaction at write time: a hit is a template id plus typed fields (driver, monitored interface
//! and its role, reason code) and the entry time. The message text is read only after the
//! transport or unit matched, and it is never stored, logged or printed.
//!
//! | Case | Result |
//! |---|---|
//! | Start, and a restart of linkwatch | the reader starts at the tail: an entry from before the start is never read, so no fact is stored twice. Entries written while linkwatch was stopped are not read |
//! | No read permission (level `basic`) | open fails: one `not_seen` with `why: permission`; a new try each 60 s with a debug log only |
//! | No journal directory at start, created later | `not_seen` with `why: missing`; the try after the directory came opens it at its tail |
//! | Journal rotation during a poll | the library sees the new file (inotify on the directory, or the 1 s stat fallback) and goes on at its start; the archived file keeps its read position |
//! | A file open for write with a torn tail entry | read with file I/O (no mmap, so no SIGBUS); the library reads only entries that the header has committed, and the torn entry on a later poll |
//! | A file that cannot be read beside files that can (a user journal, a corrupt `.journal~`) | the library skips it and scans all files again at each step; after 2 steps in a row that read nothing (for any scan time) the poll waits the rest of its 1 s: one scan a second, no spin |
//! | A corrupt or unreadable file, or a failed poll | one `gap`; the reader opens again at the tail after 60 s |
//! | Entry of a unit outside the allow-list | the library filter drops it; this code never sees it |
//! | Firmware restart or USB reset of a monitored interface | the fact, and the existing `driver_reset` host alert without a cause |
//! | Firmware restart of an interface that is not monitored | the fact without `iface`; no alert |
//! | `wlo1: firmware crashed` (no device field) of a monitored `wlo1` | the fact with `iface` and the sysfs driver, and the alert |
//! | The same template for the same device again within 10 s of its last fact (a crash dump) | dropped |
//! | A crash loop (a firmware restart every 8 s) | a fact and an alert each 10 s window: at 0, 16, 32 s; a dropped repeat does not move the window |
//! | A burst of 10 000 kernel lines | a poll ends after the step that read a hit (at most 512 entries); 32 full steps in a row (16 384 entries, over polls) are followed by a 1 s pause; the rest stays in the journal files, not in memory. A poll whose last step read 512 entries is `behind` |
//! | A backlog of lines of other units (a busy host) | a poll reads at most 32 steps of 512 entries in at most 1 s; a hit behind them goes out at the end of that poll |
//! | A hit while the journal is written slowly | the poll ends after the step that read it: at most about 1 s from the write to the store |
//! | Not Linux | `not_seen` with `why: not_linux` |

mod devices;
mod facts;
mod limits;
mod paths;
mod reader;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "journal/sys_other.rs"]
mod sys;
mod template;

#[cfg(test)]
#[cfg(unix)]
mod fixture;
#[cfg(test)]
mod portable_tests;
#[cfg(test)]
#[cfg(unix)]
mod tests;

pub use reader::{OpenError, Polled, Reader};
pub use sys::default_dirs;
