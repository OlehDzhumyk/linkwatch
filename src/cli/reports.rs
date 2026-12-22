//! `sessions`, `analyze`, `compare` and `support-report`: load sessions, build the result in a library crate,
//! print it. Each command has a `*_text` function with the whole output, so a test can read it.

use lw_config::Config;
use lw_core::{analyze, compare as cmp};
use lw_model::SessionMeta;
use lw_session::access::{self, NoSession};
use lw_session::{LoadOpts, SessionResult, load};
use lw_store::{self as store, session_id::WHICH_DATA_DIR};
use lw_support_report::{self as support_report, SupportFormat, SupportInput, SupportOpts};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The questions to the system about a folder (`evidence` asks them too). Root reads every folder:
/// the tests ask what a user without rights gets.
#[cfg(not(test))]
pub(super) const PROBE: access::Probe = access::SYSTEM;
#[cfg(test)]
pub(super) use tests::PROBE;

/// The data folder has mode 0750: only its owner and the group read it.
const DENIED: &str = "permission denied: run with sudo, or as a member of the linkwatch group";

/// `linkwatch sessions`: one line for each session, oldest first. An error after the lines when
/// this user may not read some of them.
pub(crate) fn sessions(cfg: &Config) -> anyhow::Result<bool> {
    list_sessions(cfg, &mut std::io::stdout().lock())
}

fn list_sessions(cfg: &Config, out: &mut dyn Write) -> anyhow::Result<bool> {
    let all = access::list(&cfg.data_dir, PROBE).map_err(|_| anyhow::anyhow!(DENIED))?;
    for (dir, m) in all.sessions {
        let done = if dir.join(store::SUMMARY_FILE).exists() { "done" } else { "open" };
        writeln!(out, "{}  {}  {}  {}", m.started.format("%Y-%m-%d %H:%M"), done, m.point.as_deref().unwrap_or("-"), dir.display())?;
    }
    anyhow::ensure!(all.denied.is_empty(), "{DENIED} (sessions that are not in the list: {})", all.denied.len());
    Ok(true)
}

/// A session argument is a folder, or a session id under the data folder (`lw_session`: one rule).
fn session_dir(cfg: &Config, s: &str) -> anyhow::Result<PathBuf> {
    access::named(&cfg.data_dir, s, PROBE).map_err(|e| anyhow::anyhow!(no_session_text(e, s)))
}

/// The error text for the session argument `s` (`evidence` uses it too). It ends with the argument,
/// so a person sees which of several is wrong.
pub(super) fn no_session_text(why: NoSession, s: &str) -> String {
    match why {
        NoSession::Denied => format!("{DENIED}: {s}"),
        NoSession::Missing => format!("session not found: no such folder, and no such id in the data folder ({WHICH_DATA_DIR}): {s}"),
        NoSession::NotSearched => {
            format!(
                "session not found: you may not search the current folder, and there is no such id in the data folder ({WHICH_DATA_DIR}): {s}"
            )
        }
    }
}

fn session_dirs(cfg: &Config, sessions: &[String]) -> anyhow::Result<Vec<PathBuf>> {
    sessions.iter().map(|s| session_dir(cfg, s)).collect()
}

/// The session that started last (`evidence` takes it too).
pub(super) fn newest_session(data_dir: &Path) -> anyhow::Result<PathBuf> {
    access::newest(data_dir, PROBE).map_err(|e| match e {
        NoSession::Denied => anyhow::anyhow!(DENIED),
        NoSession::Missing | NoSession::NotSearched => anyhow::anyhow!("no sessions in the data folder ({WHICH_DATA_DIR})"),
    })
}

/// The lines of a cable-modem event log file, with times in the zone of the session `meta`.
fn read_router_log(path: &Path, meta: Option<&SessionMeta>) -> anyhow::Result<Vec<analyze::RouterLine>> {
    let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    Ok(analyze::parse_router_log(&text, analyze::session_tz(meta)))
}

fn load_all(dirs: impl IntoIterator<Item = PathBuf>, reclassify: bool) -> anyhow::Result<Vec<SessionResult>> {
    dirs.into_iter().map(|d| load(&d, &LoadOpts { reclassify, ..Default::default() })).collect()
}

pub(crate) fn analyze(
    cfg: &Config,
    session: Option<String>,
    router_log: Option<PathBuf>,
    json: bool,
    reclassify: bool,
) -> anyhow::Result<bool> {
    print!("{}", analyze_text(cfg, session, router_log, json, reclassify)?);
    Ok(true)
}

fn analyze_text(
    cfg: &Config,
    session: Option<String>,
    router_log: Option<PathBuf>,
    json: bool,
    reclassify: bool,
) -> anyhow::Result<String> {
    let dir = match session {
        Some(s) => session_dir(cfg, &s)?,
        None => newest_session(&cfg.data_dir)?,
    };
    let router_log = match router_log {
        Some(p) => {
            let meta: Option<SessionMeta> = store::read::read_json_file(&dir.join(store::META_FILE));
            read_router_log(&p, meta.as_ref())?
        }
        None => vec![],
    };
    let rep = load(&dir, &LoadOpts { reclassify, router_log, max_lines: None })?.report;
    let text = analyze::analysis_text(&rep, json)?;
    if json {
        return Ok(text);
    }
    // The "Marks" table (design canary-mark-and-stats §1.3 rule 3): no note.
    let cells: Vec<_> = lw_session::evidence::marks::mark_rows(&dir, &rep).iter().map(|r| r.cell()).collect();
    Ok(lw_core::report_marks::with_marks(&rep, text, &cells, lw_core::verdict::text::Lang::En))
}

pub(crate) fn compare(cfg: &Config, sessions: Vec<String>, tolerance_s: f64, json: bool, reclassify: bool) -> anyhow::Result<bool> {
    print!("{}", compare_text(cfg, sessions, tolerance_s, json, reclassify)?);
    Ok(true)
}

fn compare_text(cfg: &Config, sessions: Vec<String>, tolerance_s: f64, json: bool, reclassify: bool) -> anyhow::Result<String> {
    let views = load_all(session_dirs(cfg, &sessions)?, reclassify)?;
    let rep = cmp::compare(views, &cmp::CompareOpts { tolerance_s: tolerance_s.max(0.0) });
    Ok(if json { format!("{}\n", serde_json::to_string_pretty(&rep)?) } else { cmp::to_markdown(&rep) })
}

pub(crate) fn support_report(
    cfg: &Config,
    sessions: Vec<String>,
    opts: &SupportOpts,
    format: SupportFormat,
    router_log: Option<PathBuf>,
    reclassify: bool,
) -> anyhow::Result<bool> {
    print!("{}", support_report_text(cfg, sessions, opts, format, router_log, reclassify)?);
    Ok(true)
}

pub(crate) fn support_report_text(
    cfg: &Config,
    sessions: Vec<String>,
    opts: &SupportOpts,
    format: SupportFormat,
    router_log: Option<PathBuf>,
    reclassify: bool,
) -> anyhow::Result<String> {
    anyhow::ensure!(sessions.len() <= 8, "at most 8 sessions supported");
    let dirs = if sessions.is_empty() { vec![newest_session(&cfg.data_dir)?] } else { session_dirs(cfg, &sessions)? };
    let views = load_all(dirs.iter().cloned(), reclassify)?;
    let site = cfg.site.file.as_ref().and_then(|p| lw_site::Site::load(p).ok());
    let router_lines = match router_log {
        Some(p) => read_router_log(&p, views.first().and_then(|v| v.meta.as_ref()))?,
        None => vec![],
    };
    let input = SupportInput { sessions: &views, site: site.as_ref(), router_audit: None, cve: None, router_log: &router_lines };
    let mut pack = support_report::build_pack(&input, opts);
    // After the pack is built: the bundles of its listed incidents, then the read marks (review 0427b r1 f4, f12).
    super::evidence::add_to_pack(&mut pack, &dirs, opts.evidence.lines);
    // The marks "bad now" (task 0428): the local reader may read notes; only an `admin` pack keeps them.
    pack.add_session_marks(&dirs, &views, true);
    Ok(match format {
        SupportFormat::Text => format!("{}\n", pack.short_text),
        SupportFormat::Md => support_report::render_markdown(&pack),
        SupportFormat::Html => support_report::render_html(&pack),
        SupportFormat::Json => format!("{}\n", serde_json::to_string_pretty(&pack)?),
    })
}

#[cfg(test)]
mod tests;
