//! `linkwatch evidence [<session>] [<key>] [--format text|json]` (ADR 0018 D6, task 0427 part b):
//! the bundle list of a session, or one bundle. It reads through the one loader
//! (`lw_session::evidence`) and only formats. It writes the `read/<key>` mark of a bundle it shows,
//! and never makes the evidence dirs (D1 rule 3). Also the evidence input of `support-report`.

use lw_config::Config;
use lw_session::evidence::{self, BundleFile, EvidenceListBody, EvidenceView, EvidenceViewBody, Marked};
use lw_support_report::{Audience, PackEvidence};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

mod text;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Format {
    #[default]
    Text,
    Json,
}

/// What the arguments name.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    List(PathBuf),
    One(PathBuf, String),
    /// Nothing found: the text for stderr.
    NotFound(String),
}

/// One argument is a session when it names one, else a key of the newest session.
fn target(data_dir: &Path, first: Option<&str>, key: Option<&str>) -> Target {
    let newest = || evidence::newest_session(data_dir).ok_or_else(|| format!("no sessions in {}", data_dir.display()));
    let named = |s: &str| evidence::session_dir(data_dir, s).ok_or_else(|| format!("no session {s}"));
    let found = match (first, key) {
        (None, _) => newest().map(Target::List),
        (Some(s), Some(k)) => named(s).map(|d| Target::One(d, k.to_owned())),
        (Some(s), None) => match named(s) {
            Ok(d) => Ok(Target::List(d)),
            Err(_) if evidence::valid_key(s) && evidence::session_dir(data_dir, s).is_none() => {
                newest().map(|d| Target::One(d, s.to_owned()))
            }
            Err(e) => Err(e),
        },
    };
    match found {
        Ok(Target::One(_, k)) if !evidence::valid_key(&k) => Target::NotFound(format!("{k} is not a bundle key")),
        Ok(t) => t,
        Err(e) => Target::NotFound(e),
    }
}

/// Runs the command. `Ok(false)`: not found (exit 1).
pub(crate) fn main(cfg: &Config, first: Option<String>, key: Option<String>, format: Format) -> anyhow::Result<bool> {
    let (out, found) = run(&cfg.data_dir, first.as_deref(), key.as_deref(), format)?;
    if found {
        print!("{out}");
    } else {
        eprint!("{out}");
    }
    Ok(found)
}

/// The output and whether the target was found.
fn run(data_dir: &Path, first: Option<&str>, key: Option<&str>, format: Format) -> anyhow::Result<(String, bool)> {
    match target(data_dir, first, key) {
        Target::NotFound(e) => Ok((format!("{e}\n"), false)),
        Target::List(dir) => {
            let body = EvidenceListBody::of(&evidence::list(&dir)?);
            let out = if format == Format::Json { format!("{}\n", serde_json::to_string_pretty(&body)?) } else { text::list(&dir, &body) };
            Ok((out, true))
        }
        Target::One(dir, key) => {
            let Some(mut v) = evidence::one(&dir, &key)? else { return Ok((format!("no bundle {key} in {}\n", dir.display()), false)) };
            let marked = mark(&dir, &mut v);
            let body = EvidenceViewBody::of(&v);
            let mut out = if format == Format::Json { format!("{}\n", serde_json::to_string_pretty(&body)?) } else { text::one(&body) };
            if format == Format::Text && !marked.is_empty() {
                let _ = writeln!(out, "{marked}");
            }
            Ok((out, true))
        }
    }
}

/// Writes the read mark of a shown bundle; the note when it was not written.
fn mark(dir: &Path, v: &mut EvidenceView) -> String {
    match evidence::mark_read(dir, v, false) {
        Ok(Marked::Written) => {
            v.item.read = true;
            String::new()
        }
        Ok(Marked::NoBundle) => String::new(),
        Ok(Marked::NoDir) => "read mark not written: the session has no evidence/read dir (the service makes it)".into(),
        Err(e) => format!("read mark not written: {e}"),
    }
}

/// The session dirs of `support-report`: the named ones, else the newest.
fn pack_dirs(data_dir: &Path, sessions: &[String]) -> Vec<PathBuf> {
    if sessions.is_empty() {
        return evidence::newest_session(data_dir).into_iter().collect();
    }
    sessions.iter().filter_map(|s| evidence::session_dir(data_dir, s)).collect()
}

/// The evidence input of `support-report` (`--evidence`: samples and events too). An `admin` pack
/// marks the bundles it gives as read (ADR 0018 D6 rule 2); a missing dir is left as it is.
pub(crate) fn pack_input(cfg: &Config, sessions: &[String], audience: Audience, lines: bool) -> anyhow::Result<PackEvidence> {
    let mut views = Vec::new();
    for dir in pack_dirs(&cfg.data_dir, sessions) {
        let vs = evidence::views(&dir)?;
        if audience == Audience::Admin {
            for v in vs.iter().filter(|v| matches!(v.bundle, BundleFile::Read(_))) {
                if let Err(e) = evidence::mark_read(&dir, v, false) {
                    eprintln!("read mark of {} not written: {e}", v.item.entry.key);
                }
            }
        }
        views.extend(vs);
    }
    Ok(PackEvidence { lines, views })
}

#[cfg(test)]
mod tests;
