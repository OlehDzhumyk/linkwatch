//! The record of the home network (docs/design/home-mode.md §6): `<data_dir>/web-home.toml`, written by
//! the service only. It names the router and the Wi-Fi of a home, so no error text holds a value
//! from it. A file that the reader does not know as a whole is bad, and a bad file means "off".

use crate::service_file::{self, FileText, date_ok, lower_hex};
use lw_model::{HomeRecord, mac_octets};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The file name in the data directory.
pub const HOME_FILE: &str = "web-home.toml";

/// The version that the reader and the writer know.
const VERSION: i64 = 1;

/// Largest file the reader reads: 4 SSIDs and 16 hashes are under 3 KiB.
const MAX_FILE_BYTES: u64 = 16 * 1024;

/// Most SSIDs of one home. Reason: one router has a name for each band and one for a mesh.
pub const MAX_SSIDS: usize = 4;

/// Longest SSID in bytes. Reason: 32 octets in the air; an octet that is not UTF-8 is read as a
/// replacement character of 3 bytes.
const MAX_SSID_BYTES: usize = 96;

/// Most declined networks. Reason: a laptop meets few networks that its owner is asked about; the list
/// must not grow without end.
pub const MAX_DECLINED: usize = 16;

/// Length of `everyone_for`: the owner fingerprint of the key file.
const OWNER_HEX_LEN: usize = crate::guests::OWNER_HEX_LEN;

/// Length of a declined network (SHA-256).
const HASH_HEX_LEN: usize = 64;

/// What the reader found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeRead {
    Missing,
    Good(HomeRecord),
    /// The text says why and never holds a value from the file.
    Bad(String),
    /// This user may not read it (the service user owns it; run as root).
    NoAccess(String),
}

/// The path of the file in `data_dir`.
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(HOME_FILE)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV1 {
    version: i64,
    enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    gateway_mac: Option<String>,
    #[serde(default)]
    ssids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    confirmed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    everyone_for: Option<String>,
    #[serde(default)]
    declined: Vec<String>,
}

/// Parses the text of the file.
pub fn parse(text: &str) -> Result<HomeRecord, String> {
    let toml_error = |e: toml::de::Error| service_file::toml_error(&e, "the keys: docs/design/home-mode.md §6");
    let table: toml::Table = toml::from_str(text).map_err(toml_error)?;
    match table.get("version") {
        None => return Err("version is missing (this linkwatch reads version 1)".into()),
        Some(toml::Value::Integer(VERSION)) => {}
        Some(_) => return Err("the version is not supported (this linkwatch reads version 1)".into()),
    }
    let f: FileV1 = toml::from_str(text).map_err(toml_error)?;
    let record = HomeRecord {
        enabled: f.enabled,
        gateway_mac: f.gateway_mac,
        ssids: f.ssids,
        confirmed: f.confirmed,
        everyone_for: f.everyone_for,
        declined: f.declined,
    };
    validate(&record)?;
    Ok(record)
}

/// The rules of a record. The reader and the writer both use it.
pub fn validate(r: &HomeRecord) -> Result<(), String> {
    if r.enabled && (r.gateway_mac.is_none() || r.confirmed.is_none()) {
        return Err("enabled = true needs gateway_mac and confirmed".into());
    }
    if r.gateway_mac.as_deref().is_some_and(|m| mac_octets(m).is_none()) {
        return Err("gateway_mac must be the MAC address of a router".into());
    }
    if r.ssids.len() > MAX_SSIDS {
        return Err(format!("at most {MAX_SSIDS} ssids; the file has {}", r.ssids.len()));
    }
    if r.ssids.iter().any(|s| !(1..=MAX_SSID_BYTES).contains(&s.len())) {
        return Err(format!("each of ssids must have 1 to {MAX_SSID_BYTES} bytes"));
    }
    if r.confirmed.as_deref().is_some_and(|d| !date_ok(d)) {
        return Err("confirmed must be a date (YYYY-MM-DD)".into());
    }
    if r.everyone_for.as_deref().is_some_and(|o| !lower_hex(o, OWNER_HEX_LEN)) {
        return Err(format!("everyone_for must be {OWNER_HEX_LEN} lower-case hex characters"));
    }
    if r.everyone_for.is_some() && !r.enabled {
        return Err("everyone_for needs enabled = true".into());
    }
    if r.declined.len() > MAX_DECLINED {
        return Err(format!("at most {MAX_DECLINED} declined networks; the file has {}", r.declined.len()));
    }
    if r.declined.iter().any(|h| !lower_hex(h, HASH_HEX_LEN)) {
        return Err(format!("each of declined must be {HASH_HEX_LEN} lower-case hex characters"));
    }
    Ok(())
}

/// Reads the file at `path`.
pub fn read(path: &Path) -> HomeRead {
    match service_file::read(path, MAX_FILE_BYTES, "the home network") {
        FileText::Missing => HomeRead::Missing,
        FileText::Bad(why) => HomeRead::Bad(why),
        FileText::NoAccess(why) => HomeRead::NoAccess(why),
        FileText::Text(text) => match parse(&text) {
            Ok(r) => HomeRead::Good(r),
            Err(why) => HomeRead::Bad(format!("{}: {why}", path.display())),
        },
    }
}

/// Writes the record to `path` in one step, mode 0600. A record that breaks a rule of [`validate`]
/// is refused, so the writer never makes a file that the reader calls bad.
pub fn write(path: &Path, record: &HomeRecord) -> Result<(), String> {
    validate(record)?;
    service_file::write(path, &render(record)?)
}

fn render(r: &HomeRecord) -> Result<String, String> {
    let r = r.clone();
    let file = FileV1 {
        version: VERSION,
        enabled: r.enabled,
        gateway_mac: r.gateway_mac,
        ssids: r.ssids,
        confirmed: r.confirmed,
        everyone_for: r.everyone_for,
        declined: r.declined,
    };
    // The error of the writer can name a value, so its text stays here.
    let body = toml::to_string(&file).map_err(|_| "cannot write the home network as TOML".to_string())?;
    Ok(format!("# linkwatch home network, written by the service. Private: it names your Wi-Fi and router.\n{body}"))
}
