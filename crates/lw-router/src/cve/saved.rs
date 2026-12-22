//! The files in `<data_dir>/cve/` and the offline bundle (spec §7.2, §7.3). All names are fixed: no
//! path holds text of a request or of a router.

use super::files::{Access, is_folder, make_dir, pack, read_file, replace_file, unpack};
use super::kev::KevList;
use super::nvd::{has_short_texts, is_cve_id, most_values};
use crate::vuln::products::ProductId;
use crate::vuln::records::{CveRecord, RecordSet};
use crate::vuln::types::{Source, SourceStatus};
use crate::vuln::verdict::{is_complete, record_sources};
use anyhow::{Context, bail, ensure};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) const RECORDS_FILE: &str = "records.json.gz";
pub(super) const KEV_FILE: &str = "kev.json";
pub(super) const BUNDLE_FILE: &str = "bundle.json.gz";

/// The most bytes of a file, packed and unpacked (spec §7.3).
const MAX_CONTENT_BYTES: usize = 16 * 1024 * 1024;

/// A file with more values is refused: 3 bytes of a file can need 24 bytes and more in memory. The
/// records at the limits of `vuln/limits.rs` fit. The largest real file had 45 268 (OpenWrt, 2026-12-22).
const MAX_CONTENT_VALUES: usize = 600_000;

/// The format of the files that this version writes. A change of a type in `vuln/records.rs` needs a
/// new number: an older version then says that the file is newer.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved<T> {
    format: u32,
    data: T,
}

/// Read first: the rest of a newer file can have another shape.
#[derive(Deserialize)]
struct Head {
    format: Option<u32>,
}

/// The folder of the CVE check in the data directory.
pub(super) struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("cve") }
    }

    /// The records of the last complete fetch. `Ok(None)`: no file.
    pub fn records(&self) -> anyhow::Result<Option<RecordSet>> {
        self.read(RECORDS_FILE)?.map(|bytes| parse_records(&bytes)).transpose()
    }

    pub fn bundle(&self) -> anyhow::Result<Option<RecordSet>> {
        Ok(self.read(BUNDLE_FILE)?.map(|bytes| parse_records(&bytes)).transpose()?.map(as_bundle))
    }

    pub fn kev(&self) -> anyhow::Result<Option<KevList>> {
        self.read(KEV_FILE)?.map(|bytes| from_json(&bytes)).transpose()
    }

    pub fn save_records(&self, set: &RecordSet) -> anyhow::Result<()> {
        self.write(RECORDS_FILE, &pack(&to_json(set)?)?)
    }

    pub fn save_kev(&self, list: &KevList) -> anyhow::Result<()> {
        self.write(KEV_FILE, &to_json(list)?)
    }

    fn read(&self, name: &str) -> anyhow::Result<Option<Vec<u8>>> {
        if !is_folder(&self.dir)? {
            return Ok(None);
        }
        Ok(read_file(&self.dir.join(name), MAX_CONTENT_BYTES)?)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> anyhow::Result<()> {
        make_dir(&self.dir)?;
        Ok(replace_file(&self.dir.join(name), Access::Service, |file| file.write_all(bytes))?)
    }
}

/// Reads the bundle that a person names. It must hold the records of `product`.
pub fn read_bundle(path: &Path, product: &ProductId) -> anyhow::Result<RecordSet> {
    let bytes = read_file(path, MAX_CONTENT_BYTES)?.context("there is no such file")?;
    let set = parse_records(&bytes)?;
    ensure!(set.product == *product, OTHER_PRODUCT);
    Ok(as_bundle(set))
}

pub(super) const OTHER_PRODUCT: &str = "it holds the records of another product";

/// Writes the records for a host without Internet. Only a complete set makes a bundle.
pub fn write_bundle(path: &Path, set: &RecordSet) -> anyhow::Result<()> {
    ensure!(is_complete(set) && !set.records.is_empty(), "the records are not complete");
    let packed = pack(&to_json(set)?)?;
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => bail!("the path is not a plain file"),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    Ok(replace_file(path, Access::Everyone, |file| file.write_all(&packed))?)
}

const TOO_MANY_VALUES: &str = "its content has too many values";

fn to_json<T: Serialize>(data: &T) -> anyhow::Result<Vec<u8>> {
    let json = serde_json::to_vec(&Saved { format: FORMAT, data })?;
    ensure!(json.len() <= MAX_CONTENT_BYTES, "the content is above {MAX_CONTENT_BYTES} bytes");
    ensure!(most_values(&json) <= MAX_CONTENT_VALUES, TOO_MANY_VALUES);
    Ok(json)
}

/// An error never holds the text of the parser: that text can quote the file.
fn from_json<T: DeserializeOwned>(json: &[u8]) -> anyhow::Result<T> {
    ensure!(most_values(json) <= MAX_CONTENT_VALUES, TOO_MANY_VALUES);
    let head: Head = serde_json::from_slice(json).map_err(|_| not_readable())?;
    match head.format {
        None | Some(0) => bail!("it is not a file of linkwatch"),
        Some(FORMAT) => Ok(serde_json::from_slice::<Saved<T>>(json).map_err(|_| not_readable())?.data),
        Some(_) => bail!("a newer linkwatch wrote it"),
    }
}

fn not_readable() -> anyhow::Error {
    anyhow::anyhow!("its content is not readable")
}

fn parse_records(packed: &[u8]) -> anyhow::Result<RecordSet> {
    let set: RecordSet = from_json(&unpack(packed, MAX_CONTENT_BYTES)?)?;
    let mut ids = HashSet::new();
    let is_good = |record: &CveRecord| is_cve_id(&record.id) && has_short_texts(record);
    if set.records.iter().all(|record| is_good(record) && ids.insert(record.id.as_str())) { Ok(set) } else { Err(not_readable()) }
}

/// A complete bundle is one source. Its date is the date of the fetch: two dates are no date, and
/// then the data is old. An incomplete set keeps its sources, so the check says "incomplete".
fn as_bundle(mut set: RecordSet) -> RecordSet {
    if !is_complete(&set) {
        return set;
    }
    let dates: HashSet<_> = record_sources(&set.sources).map(|source| source.as_of).collect();
    let as_of = if dates.len() == 1 { dates.into_iter().next().flatten() } else { None };
    let count = u32::try_from(set.records.len()).unwrap_or(u32::MAX);
    set.sources.retain(|source| source.source == Source::Kev);
    set.sources.insert(0, SourceStatus { source: Source::Bundle, ok: true, as_of, received: count, total: count });
    set
}

#[cfg(test)]
mod tests;
