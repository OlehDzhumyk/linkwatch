//! Evidence levels (task 0431, docs/design/evidence-levels.md): the one table of what each level
//! reads ([`Sources::sources`]) and the one rule of the level in force ([`effective_level`]).
//! No other file names a level for a source choice. Pure: the caller gives the file text and the time.

use crate::Intervals;
pub use lw_model::{EvidenceLevel, LevelSource};
use serde::{Deserialize, Deserializer, Serialize};

pub mod limits {
    /// The longest `deep`: playbooks P2, P6 and P8 ask for 48 h; 72 h leaves a margin (owner 2026-12-09).
    pub const DEEP_MAX_HOURS: u32 = 72;
    /// `linkwatch level deep` without `--hours`: the 48 h of the playbooks.
    pub const DEEP_DEFAULT_HOURS: u32 = 48;
    /// Free disk that `deep` needs above `storage.min_free_bytes`: its faster records must not
    /// push the store into disk pressure (1 GiB, design §5 rule 3).
    pub const DEEP_MIN_FREE_BYTES: u64 = 1 << 30;
    /// The version of the runtime file this version writes and reads.
    pub const RUNTIME_VERSION: u32 = 1;
}

/// The runtime file of `deep` in the data dir (design §5).
pub const RUNTIME_FILE: &str = "evidence-level.json";

/// The unit drop-in of `diagnose` (design §4.3): `linkwatch level diagnose` writes it, `basic` removes it.
pub const DROPIN_PATH: &str = "/etc/systemd/system/linkwatch.service.d/50-evidence-diagnose.conf";
/// The bytes of the drop-in: the packaged template, so the two can never differ.
pub const DROPIN: &str = include_str!("../../../deploy/linkwatch.service.d/50-evidence-diagnose.conf");
/// The command that makes systemd read a new drop-in. The CLI prints it; it never runs it.
pub const RESTART_LINE: &str = "sudo systemctl daemon-reload && sudo systemctl restart linkwatch";

/// `[evidence]`: the configured level. `deep` is never in the file: it is time-limited.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Evidence {
    /// `basic` (default) or `diagnose`.
    #[serde(deserialize_with = "configured_level")]
    pub level: EvidenceLevel,
}

/// The error for `deep` in the config file. A fixed text: the error rule (`toml_text`) shows it whole.
pub(crate) const DEEP_REFUSED: &str = "evidence.level = \"deep\" is not allowed in the config file: deep is time-limited and set only at run time; \
     fix: remove the line and run `linkwatch level deep --hours N`";

/// The values the config file may hold. `deep` is refused with the command that sets it.
fn configured_level<'de, D: Deserializer<'de>>(d: D) -> Result<EvidenceLevel, D::Error> {
    use serde::de::Error;
    let text = String::deserialize(d)?;
    match text.as_str() {
        "basic" => Ok(EvidenceLevel::Basic),
        "diagnose" => Ok(EvidenceLevel::Diagnose),
        "deep" => Err(D::Error::custom(DEEP_REFUSED)),
        other => Err(D::Error::unknown_variant(other, &["basic", "diagnose"])),
    }
}

/// What a level reads beyond the probes, link, Wi-Fi and the other `basic` collectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceSet {
    /// The journal reader (task 0423).
    pub journal: bool,
    /// The faster non-measurement intervals of `deep` ([`SourceSet::intervals`]).
    pub deep: bool,
}

/// The one table of design §2: what each level reads.
pub trait Sources {
    fn sources(self) -> SourceSet;
}

impl Sources for EvidenceLevel {
    fn sources(self) -> SourceSet {
        match self {
            EvidenceLevel::Basic => SourceSet { journal: false, deep: false },
            EvidenceLevel::Diagnose => SourceSet { journal: true, deep: false },
            EvidenceLevel::Deep => SourceSet { journal: false, deep: true },
        }
    }
}

/// The intervals of `deep` (design §2): station details 1 s, survey 2 s, host samples 5 s, scan 600 s.
const DEEP_WIFI_S: u64 = 1;
const DEEP_SURVEY_S: u64 = 2;
const DEEP_HOST_S: u64 = 5;
const DEEP_SCAN_S: u64 = 600;

impl SourceSet {
    /// The sources of `level` in force on top of the `configured` level (`deep` adds to it).
    pub fn of(configured: EvidenceLevel, level: EvidenceLevel) -> Self {
        let (c, l) = (configured.sources(), level.sources());
        Self { journal: c.journal || l.journal, deep: c.deep || l.deep }
    }

    /// The sources that the run tries to open; one it cannot open is "set, not met".
    pub fn opened(self) -> Vec<LevelSource> {
        if self.journal { vec![LevelSource::Journal] } else { Vec::new() }
    }

    /// The intervals in force (design §2 rules 2 and 3). `deep` changes only the non-measurement
    /// intervals, so it never splits a session. Faster wins, and 0 (off) stays 0.
    pub fn intervals(self, base: &Intervals) -> Intervals {
        if !self.deep {
            return base.clone();
        }
        let faster = |v: u64, d: u64| if v == 0 { 0 } else { v.min(d) };
        Intervals {
            wifi_s: faster(base.wifi_s, DEEP_WIFI_S),
            survey_s: faster(base.survey_s, DEEP_SURVEY_S),
            host_s: faster(base.host_s, DEEP_HOST_S),
            scan_s: faster(base.scan_s, DEEP_SCAN_S),
            ..base.clone()
        }
    }
}

/// Who wrote the runtime file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetBy {
    Cli,
    Web,
}

/// `<data_dir>/evidence-level.json`: a `deep` request with its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeFile {
    pub v: u32,
    pub level: EvidenceLevel,
    pub until: chrono::DateTime<chrono::Utc>,
    pub set_by: SetBy,
    pub set_at: chrono::DateTime<chrono::Utc>,
}

impl RuntimeFile {
    /// A `deep` request of `hours` (1 to [`limits::DEEP_MAX_HOURS`]) from `now`. A larger or
    /// smaller value is refused, not cut.
    pub fn deep(hours: u32, set_by: SetBy, now: chrono::DateTime<chrono::Utc>) -> Result<Self, String> {
        if !(1..=limits::DEEP_MAX_HOURS).contains(&hours) {
            return Err(format!("hours must be 1 to {}, not {hours}", limits::DEEP_MAX_HOURS));
        }
        let until = now + chrono::Duration::hours(i64::from(hours));
        Ok(Self { v: limits::RUNTIME_VERSION, level: EvidenceLevel::Deep, until, set_by, set_at: now })
    }
}

/// The level in force and the end of `deep` (design §5 rule 4). A file with `until` in the past,
/// a higher `v`, a parse error, another level, or a span `until - set_at` above
/// [`limits::DEEP_MAX_HOURS`] (a file written by hand: r1 f5) gives the configured level; the run
/// then deletes it.
pub fn effective_level(
    configured: EvidenceLevel,
    runtime_file: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> (EvidenceLevel, Option<chrono::DateTime<chrono::Utc>>) {
    let deep = runtime_file.and_then(|t| serde_json::from_str::<RuntimeFile>(t).ok()).filter(|f| {
        f.v <= limits::RUNTIME_VERSION
            && f.level == EvidenceLevel::Deep
            && f.until > now
            && f.until - f.set_at <= chrono::Duration::hours(i64::from(limits::DEEP_MAX_HOURS))
    });
    match deep {
        Some(f) => (EvidenceLevel::Deep, Some(f.until)),
        None => (configured, None),
    }
}

/// `deep` may go on: free disk is at least [`limits::DEEP_MIN_FREE_BYTES`] above `min_free_bytes`.
/// Unknown free space does not end it.
pub fn deep_disk_ok(free_bytes: Option<u64>, min_free_bytes: u64) -> bool {
    free_bytes.is_none_or(|f| f >= min_free_bytes.saturating_add(limits::DEEP_MIN_FREE_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use chrono::{DateTime, Utc};

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap_or_default()
    }

    fn file(v: u32, level: &str, until: i64) -> String {
        format!(r#"{{"v":{v},"level":"{level}","until":"{}","set_by":"cli","set_at":"{}"}}"#, at(until).to_rfc3339(), at(0).to_rfc3339())
    }

    #[test]
    fn the_config_takes_basic_and_diagnose_and_refuses_deep_with_a_fix() {
        assert_eq!(Config::from_toml("").unwrap().evidence.level, EvidenceLevel::Basic);
        assert_eq!(Config::from_toml("[evidence]\nlevel = \"diagnose\"").unwrap().evidence.level, EvidenceLevel::Diagnose);
        let err = Config::from_toml("[evidence]\nlevel = \"deep\"").unwrap_err().to_string();
        assert!(err.contains("fix: remove the line and run `linkwatch level deep --hours N`"), "{err}");
        let err = Config::from_toml("[evidence]\nlevel = \"loud\"").unwrap_err().to_string();
        assert!(
            err.contains("line 2, key level: the value is not permitted; the permitted values are basic, diagnose")
                && !err.contains("loud"),
            "{err}"
        );
    }

    #[test]
    fn the_runtime_file_gives_deep_only_while_it_is_valid() {
        let b = EvidenceLevel::Basic;
        let d = EvidenceLevel::Diagnose;
        type Row = (EvidenceLevel, Option<String>, (EvidenceLevel, Option<DateTime<Utc>>));
        let rows: [Row; 9] = [
            (b, None, (b, None)),
            (d, Some(file(1, "deep", 60)), (EvidenceLevel::Deep, Some(at(60)))),
            // `until` in the past or now: the configured level.
            (d, Some(file(1, "deep", -1)), (d, None)),
            (b, Some(file(1, "deep", 0)), (b, None)),
            // A higher `v`, another level, a parse error.
            (b, Some(file(2, "deep", 60)), (b, None)),
            (b, Some(file(1, "diagnose", 60)), (b, None)),
            (b, Some("{not json".into()), (b, None)),
            // A span above 72 h from `set_at` (a file written by hand): the configured level.
            (b, Some(file(1, "deep", 72 * 3600)), (EvidenceLevel::Deep, Some(at(72 * 3600)))),
            (b, Some(file(1, "deep", 72 * 3600 + 1)), (b, None)),
        ];
        for (configured, text, want) in rows {
            assert_eq!(effective_level(configured, text.as_deref(), at(0)), want, "{text:?}");
        }
    }

    #[test]
    fn deep_hours_are_1_to_72_and_a_wrong_value_is_refused_not_cut() {
        let f = RuntimeFile::deep(48, SetBy::Web, at(0)).unwrap();
        assert_eq!((f.until, f.level, f.v), (at(48 * 3600), EvidenceLevel::Deep, 1));
        assert_eq!(effective_level(EvidenceLevel::Basic, Some(&serde_json::to_string(&f).unwrap()), at(0)).0, EvidenceLevel::Deep);
        assert!(RuntimeFile::deep(72, SetBy::Cli, at(0)).is_ok());
        assert_eq!(RuntimeFile::deep(0, SetBy::Cli, at(0)).unwrap_err(), "hours must be 1 to 72, not 0");
        assert_eq!(RuntimeFile::deep(73, SetBy::Cli, at(0)).unwrap_err(), "hours must be 1 to 72, not 73");
    }

    #[test]
    fn each_level_reads_its_sources_and_deep_adds_to_the_configured_level() {
        assert_eq!(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Basic), SourceSet { journal: false, deep: false });
        assert_eq!(SourceSet::of(EvidenceLevel::Diagnose, EvidenceLevel::Diagnose).opened(), vec![LevelSource::Journal]);
        assert_eq!(SourceSet::of(EvidenceLevel::Diagnose, EvidenceLevel::Deep), SourceSet { journal: true, deep: true });
        assert_eq!(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Deep).opened(), vec![]);
    }

    #[test]
    fn deep_needs_one_gib_above_the_store_margin() {
        let min = 200 << 20;
        assert!(deep_disk_ok(Some(min + limits::DEEP_MIN_FREE_BYTES), min));
        assert!(!deep_disk_ok(Some(min + limits::DEEP_MIN_FREE_BYTES - 1), min));
        assert!(deep_disk_ok(None, min));
    }
}
