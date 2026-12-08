//! The lease files of one interface, read again only when the time or the size of a file changes.
//! Every read is bounded: regular files only, their last [`MAX_BYTES`], [`MAX_ENTRIES`] names.

use super::{Facts, Parsed, dhclient, dhcpcd, keyfile};
use crate::model::LeaseSource;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// dhclient appends a block of about 500 bytes at each renewal: the current one is at the end.
const MAX_BYTES: u64 = 64 * 1024;
/// A state directory holds one file per connection or interface: far fewer than this.
const MAX_ENTRIES: usize = 1024;
/// The length of the connection id in a NetworkManager file name.
const UUID_LEN: usize = 36;

/// Where the clients keep their lease files.
#[derive(Debug, Clone)]
pub struct LeaseDirs {
    networkd: PathBuf,
    network_manager: PathBuf,
    dhclient: Vec<PathBuf>,
    dhcpcd: Vec<PathBuf>,
}

impl LeaseDirs {
    /// The directories below `root` (`/` on a host).
    pub fn under(root: &Path) -> Self {
        let at = |p: &str| root.join(p);
        Self {
            networkd: at("run/systemd/netif/leases"),
            network_manager: at("var/lib/NetworkManager"),
            dhclient: vec![at("var/lib/dhcp"), at("var/lib/dhclient"), at("var/lib/NetworkManager")],
            dhcpcd: vec![at("var/lib/dhcpcd"), at("var/lib/dhcpcd5"), at("var/db/dhcpcd")],
        }
    }
}

/// One lease file of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Found {
    Lease {
        facts: Box<Facts>,
        written: SystemTime,
    },
    Incomplete {
        written: SystemTime,
    },
    /// A file or a directory that this user may not read.
    Denied,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Keyfile(LeaseSource),
    Dhclient,
    Dhcpcd,
}

type Key = (PathBuf, String);

#[derive(Debug)]
pub(super) struct Finder {
    dirs: LeaseDirs,
    /// The parsed content of a complete file, with the time and size it had.
    cache: HashMap<Key, (SystemTime, u64, Parsed)>,
}

impl Finder {
    pub(super) fn new(dirs: LeaseDirs) -> Self {
        Self { dirs, cache: HashMap::new() }
    }

    pub(super) fn find(&mut self, iface: &str, ifindex: Option<u32>) -> Vec<Found> {
        let mut out = Vec::new();
        let mut files: Vec<(PathBuf, Kind)> = Vec::new();
        if let Some(i) = ifindex {
            files.push((self.dirs.networkd.join(i.to_string()), Kind::Keyfile(LeaseSource::Networkd)));
        }
        let nm = Kind::Keyfile(LeaseSource::NetworkManager);
        list(&self.dirs.network_manager, |n| is_internal(n, iface), nm, &mut files, &mut out);
        for dir in &self.dirs.dhclient {
            list(dir, is_dhclient, Kind::Dhclient, &mut files, &mut out);
        }
        for dir in &self.dirs.dhcpcd {
            list(dir, |n| is_dhcpcd(n, iface), Kind::Dhcpcd, &mut files, &mut out);
        }
        // Forget the files of this interface that are gone.
        self.cache.retain(|(path, i), _| i != iface || files.iter().any(|(p, _)| p == path));
        for (path, kind) in files {
            match self.read(&path, kind, iface) {
                Ok((Parsed::Lease(facts), written)) => out.push(Found::Lease { facts, written }),
                Ok((Parsed::Incomplete, written)) => out.push(Found::Incomplete { written }),
                Ok((Parsed::NoLease, _)) => {}
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => out.push(Found::Denied),
                Err(_) => {}
            }
        }
        out
    }

    fn read(&mut self, path: &Path, kind: Kind, iface: &str) -> io::Result<(Parsed, SystemTime)> {
        let meta = std::fs::metadata(path)?;
        // A pipe or a device could block the read.
        if !meta.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (written, len) = (meta.modified()?, meta.len());
        let key = (path.to_path_buf(), iface.to_string());
        if let Some((_, _, parsed)) = self.cache.get(&key).filter(|(t, l, _)| *t == written && *l == len) {
            return Ok((parsed.clone(), written));
        }
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(len.saturating_sub(MAX_BYTES)))?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let parsed = parse(&bytes, kind, iface, written);
        match parsed {
            Parsed::Incomplete => drop(self.cache.remove(&key)),
            _ => drop(self.cache.insert(key, (written, len, parsed.clone()))),
        }
        Ok((parsed, written))
    }
}

/// Parses a file and gives a lease the time of the write when the file states no start.
fn parse(bytes: &[u8], kind: Kind, iface: &str, written: SystemTime) -> Parsed {
    let mut parsed = match kind {
        Kind::Keyfile(source) => keyfile::parse(&String::from_utf8_lossy(bytes), source),
        Kind::Dhclient => dhclient::parse(&String::from_utf8_lossy(bytes), iface),
        Kind::Dhcpcd => dhcpcd::parse(bytes),
    };
    if let Parsed::Lease(f) = &mut parsed {
        f.start.get_or_insert(written);
    }
    parsed
}

fn list(dir: &Path, wanted: impl Fn(&str) -> bool, kind: Kind, files: &mut Vec<(PathBuf, Kind)>, out: &mut Vec<Found>) {
    match std::fs::read_dir(dir) {
        Ok(entries) => files.extend(
            entries
                .take(MAX_ENTRIES)
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_str().is_some_and(&wanted))
                .map(|e| (e.path(), kind)),
        ),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => out.push(Found::Denied),
        Err(_) => {}
    }
}

/// `internal-<connection id>-<interface>.lease`.
fn is_internal(name: &str, iface: &str) -> bool {
    name.strip_prefix("internal-").and_then(|n| n.get(UUID_LEN..)).and_then(|n| n.strip_prefix('-')).and_then(|n| n.strip_suffix(".lease"))
        == Some(iface)
}

/// `dhclient*.lease(s)`: the block of a lease names its interface. `dhclient6` files are IPv6.
fn is_dhclient(name: &str) -> bool {
    name.starts_with("dhclient") && !name.starts_with("dhclient6") && (name.ends_with(".lease") || name.ends_with(".leases"))
}

/// `<interface>.lease` or `<interface>-<SSID>.lease` (old versions: with the prefix `dhcpcd-`).
fn is_dhcpcd(name: &str, iface: &str) -> bool {
    let Some(stem) = name.strip_suffix(".lease") else { return false };
    let stem = stem.strip_prefix("dhcpcd-").unwrap_or(stem);
    stem.strip_prefix(iface).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}
