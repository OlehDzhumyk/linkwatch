//! The text of the key file: the reader of versions 1 and 2, and the writer of version 2.

use super::{Guest, GuestsFile, Kind, TIME_FORM, validate};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

/// The version that the writer makes.
const VERSION: i64 = 2;

/// The first version: view keys only, without an end date (ADR 0017).
const VERSION_1: i64 = 1;

/// Life of an entry of a version 1 file, from its import. Reason: the life of a new key and of the
/// cookie (90 days), so a guest from before the update signs in again once per season.
const IMPORT_DAYS: i64 = 90;

/// An entry of a version 1 file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryV1 {
    name: String,
    kind: String,
    secret_sha256: String,
    created: String,
    made_by: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV1 {
    #[serde(rename = "version")]
    _version: toml::Value,
    owner: String,
    #[serde(default)]
    credential: Vec<EntryV1>,
}

/// An entry of a version 2 file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryV2 {
    name: String,
    kind: String,
    secret_sha256: String,
    created: String,
    expires: String,
    last_used: Option<String>,
    made_by: String,
    label: Option<String>,
    approved_by: Option<String>,
}

/// `old_cookies_ended` is required: a file that lost it must not let old cookies in again.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV2 {
    #[serde(rename = "version")]
    _version: toml::Value,
    owner: String,
    old_cookie_until: Option<String>,
    old_cookies_ended: bool,
    #[serde(default)]
    credential: Vec<EntryV2>,
}

#[derive(Serialize)]
struct FileOut<'a> {
    version: i64,
    owner: &'a str,
    old_cookie_until: Option<&'a str>,
    old_cookies_ended: bool,
    credential: &'a [Guest],
}

/// Parses the text of the file. `now` is the import time of the entries of a version 1 file.
pub fn parse(text: &str, now: DateTime<Utc>) -> Result<GuestsFile, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| toml_error(&e))?;
    let file = match table.get("version") {
        None => return Err("version is missing (this linkwatch reads versions 1 and 2)".into()),
        Some(toml::Value::Integer(VERSION_1)) => import(toml::from_str(text).map_err(|e| toml_error(&e))?, now)?,
        Some(toml::Value::Integer(VERSION)) => version_2(toml::from_str(text).map_err(|e| toml_error(&e))?)?,
        Some(_) => return Err("the version is not supported (this linkwatch reads versions 1 and 2)".into()),
    };
    validate(&file)?;
    Ok(file)
}

/// A version 1 file: each entry must be `view` and gets an end date.
fn import(raw: FileV1, now: DateTime<Utc>) -> Result<GuestsFile, String> {
    let expires = (now + TimeDelta::days(IMPORT_DAYS)).format(TIME_FORM).to_string();
    let entry = |(i, e): (usize, EntryV1)| {
        if e.kind != "view" {
            return Err(format!("credential {}: kind must be \"view\" in a version 1 file", i + 1));
        }
        Ok(Guest {
            name: e.name,
            kind: Kind::View,
            secret_sha256: e.secret_sha256,
            created: e.created,
            expires: expires.clone(),
            last_used: None,
            made_by: e.made_by,
            label: None,
            approved_by: None,
        })
    };
    let guests = raw.credential.into_iter().enumerate().map(entry).collect::<Result<_, _>>()?;
    Ok(GuestsFile { owner: raw.owner, old_cookie_until: None, old_cookies_ended: false, guests })
}

fn version_2(raw: FileV2) -> Result<GuestsFile, String> {
    let entry = |(i, e): (usize, EntryV2)| {
        let kind = match e.kind.as_str() {
            "host" => Kind::Host,
            "full" => Kind::Full,
            "view" => Kind::View,
            _ => return Err(format!("credential {}: kind must be \"host\", \"full\" or \"view\"", i + 1)),
        };
        Ok(Guest {
            name: e.name,
            kind,
            secret_sha256: e.secret_sha256,
            created: e.created,
            expires: e.expires,
            last_used: e.last_used,
            made_by: e.made_by,
            label: e.label,
            approved_by: e.approved_by,
        })
    };
    let guests = raw.credential.into_iter().enumerate().map(entry).collect::<Result<_, _>>()?;
    Ok(GuestsFile { owner: raw.owner, old_cookie_until: raw.old_cookie_until, old_cookies_ended: raw.old_cookies_ended, guests })
}

/// A TOML error without the value or the key: an unknown key can be a pasted secret.
fn toml_error(e: &toml::de::Error) -> String {
    let msg = e.message();
    if msg.starts_with("unknown field") {
        "unknown key (the keys of each version: docs/design/home-mode.md §4)".into()
    } else if msg.starts_with("missing field") {
        "a key is missing".into()
    } else if msg.starts_with("duplicate") {
        "duplicate key".into()
    } else {
        "not valid TOML for this file".into()
    }
}

/// The text of the file, always version 2.
pub fn render(file: &GuestsFile) -> String {
    let out = FileOut {
        version: VERSION,
        owner: &file.owner,
        old_cookie_until: file.old_cookie_until.as_deref(),
        old_cookies_ended: file.old_cookies_ended,
        credential: &file.guests,
    };
    let body = toml::to_string(&out).unwrap_or_default();
    format!(
        "# linkwatch keys of browsers, written by the service. Hashes only, no secret.\n\
         # Revoke: sudo linkwatch web revoke <name>    All: sudo linkwatch web revoke --all\n{body}"
    )
}
