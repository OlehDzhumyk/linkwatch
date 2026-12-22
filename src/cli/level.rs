//! `linkwatch level`: show or set the evidence level (task 0431, docs/design/evidence-levels.md §4).
//! `basic` and `diagnose` change one line of the config file and the unit drop-in (root only);
//! `deep` writes the runtime file in the data dir (root or the user `linkwatch`). It never runs
//! `systemctl` or another program: it prints the command to run.

use lw_config::Config;
use lw_config::evidence::{DROPIN, DROPIN_PATH, RESTART_LINE, RUNTIME_FILE, RuntimeFile, SetBy, Sources, effective_level};
use lw_model::EvidenceLevel;
use lw_run::level_task;
use lw_store::session_id::WHICH_DATA_DIR;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The config file of the packaged unit (`deploy/linkwatch.service`), when `--config` is not given.
pub(crate) const DEFAULT_CONFIG: &str = "/etc/linkwatch/linkwatch.toml";
/// The refusal where the command cannot keep the owner and the rights of the config file (not Unix).
const NO_OWNER_LINE: &str = "this OS cannot keep the owner and the rights of the config file, so level basic and level diagnose change nothing here; edit [evidence] level by hand";
const SUDO_LINE: &str = "run with sudo: the config file and the unit drop-in belong to root";

/// The level argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum LevelArg {
    Basic,
    Diagnose,
    Deep,
}

/// What the command changes on the host. Tests give paths in a temporary directory.
pub(crate) struct Host {
    pub(crate) root: bool,
    pub(crate) config: PathBuf,
    pub(crate) dropin: PathBuf,
    pub(crate) now: chrono::DateTime<chrono::Utc>,
}

/// The flags of the command.
pub(crate) struct Opts {
    pub(crate) level: Option<LevelArg>,
    pub(crate) hours: u32,
    pub(crate) off: bool,
}

/// The command on this host; `Ok(false)` is exit code 1.
pub(crate) fn main(cfg: &Config, config: Option<&Path>, o: &Opts) -> anyhow::Result<bool> {
    let (cfg, config) = resolve(cfg, config, Path::new(DEFAULT_CONFIG))?;
    let host = Host { root: lw_check::web_access::is_root(), config, dropin: PathBuf::from(DROPIN_PATH), now: chrono::Utc::now() };
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(run(&cfg, &host, o, &mut stdout.lock(), &mut stderr.lock()))
}

/// The config of the command and the file it edits. Without `--config` both come from `default`
/// when it exists (review r1 f1), so the read, the write and `data_dir` agree. A `data_dir` other
/// than the built-in one came from `--data-dir` and wins.
pub(crate) fn resolve(cfg: &Config, config: Option<&Path>, default: &Path) -> anyhow::Result<(Config, PathBuf)> {
    if let Some(p) = config {
        return Ok((cfg.clone(), p.to_path_buf()));
    }
    if !default.exists() {
        return Ok((cfg.clone(), default.to_path_buf()));
    }
    let mut file = Config::load(Some(default))?;
    if cfg.data_dir != Config::default().data_dir {
        file.data_dir.clone_from(&cfg.data_dir);
    }
    Ok((file, default.to_path_buf()))
}

fn say(w: &mut dyn Write, line: &str) {
    let _ = writeln!(w, "{line}");
}

/// Runs the command; false is exit code 1.
pub(crate) fn run(cfg: &Config, host: &Host, o: &Opts, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let res = match o.level {
        None if o.off => Err("--off ends deep: linkwatch level deep --off".to_string()),
        None => {
            show(cfg, host, out);
            Ok(())
        }
        Some(LevelArg::Deep) => deep(&cfg.data_dir, o, host.now, out),
        Some(_) if o.off => Err("--off ends deep: linkwatch level deep --off".to_string()),
        Some(l) => set_configured(host, if l == LevelArg::Diagnose { EvidenceLevel::Diagnose } else { EvidenceLevel::Basic }, out),
    };
    match res {
        Ok(()) => true,
        Err(e) => {
            say(err, &format!("error: {e}"));
            false
        }
    }
}

/// `linkwatch level`: the configured level, the level in force, the end of `deep`, and each source
/// that is "set, not met".
fn show(cfg: &Config, host: &Host, out: &mut dyn Write) {
    say(out, &format!("configured: {}", cfg.evidence.level.as_str()));
    let (asked, until) = effective_level(cfg.evidence.level, level_task::read_runtime(&cfg.data_dir).as_deref(), host.now);
    if let (EvidenceLevel::Deep, Some(u)) = (asked, until) {
        say(out, &format!("deep asked until {}", local(u)));
    }
    let live = level_task::live_session_dir(&cfg.data_dir, host.now, cfg.intervals.heartbeat_s);
    match live.map(|d| level_task::last_level_event(&d)) {
        None => say(out, "in force: not known, linkwatch is not running"),
        Some(None) => say(out, "in force: not recorded yet"),
        Some(Some(ev)) => {
            let until = ev.until.map(|u| format!(" until {}", local(u))).unwrap_or_default();
            say(out, &format!("in force: {}{until}", ev.level.as_str()));
            for s in &ev.not_met {
                let code = serde_json::to_value(s).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                say(out, &format!("set, not met: {code}"));
            }
        }
    }
}

fn local(t: chrono::DateTime<chrono::Utc>) -> String {
    t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()
}

/// The error text of a runtime file that was not written or removed. It never holds the data dir
/// path.
fn runtime_failure(e: std::io::Error) -> String {
    let text = match e.kind() {
        std::io::ErrorKind::PermissionDenied => "cannot write in the data dir: run with sudo, or as the user linkwatch".to_owned(),
        _ => format!("cannot write {RUNTIME_FILE} in the data dir: {e}"),
    };
    format!("{text} ({WHICH_DATA_DIR})")
}

/// `linkwatch level deep --hours N` and `--off`: the runtime file; the run reads it within 10 s.
fn deep(data_dir: &Path, o: &Opts, now: chrono::DateTime<chrono::Utc>, out: &mut dyn Write) -> Result<(), String> {
    if o.off {
        let removed = level_task::remove_runtime(data_dir).map_err(runtime_failure)?;
        say(out, if removed { "deep ends; the configured level returns within 10 s" } else { "deep is not set" });
        return Ok(());
    }
    let f = RuntimeFile::deep(o.hours, SetBy::Cli, now)?;
    level_task::write_runtime(data_dir, &f).map_err(runtime_failure)?;
    say(out, &format!("deep until {}; the service uses it within 10 s, no restart", local(f.until)));
    Ok(())
}

/// `sudo linkwatch level basic|diagnose`: the key, then the drop-in. Nothing is written when one
/// step is refused before it.
fn set_configured(host: &Host, level: EvidenceLevel, out: &mut dyn Write) -> Result<(), String> {
    if !cfg!(unix) {
        return Err(NO_OWNER_LINE.into());
    }
    if !host.root {
        return Err(SUDO_LINE.into());
    }
    write_key(&host.config, level)?;
    say(out, &format!("{}: [evidence] level = \"{}\"", host.config.display(), level.as_str()));
    if level.sources().journal {
        write_dropin(&host.dropin).map_err(|e| format!("cannot write {}: {e}", host.dropin.display()))?;
        say(out, &format!("wrote {}", host.dropin.display()));
    } else {
        match std::fs::remove_file(&host.dropin) {
            Ok(()) => say(out, &format!("removed {}", host.dropin.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot remove {}: {e}", host.dropin.display())),
        }
    }
    say(out, &format!("restart to use it: {RESTART_LINE}"));
    Ok(())
}

/// The new text of the config file, or None for a shape this edit does not change (design §4.2).
pub(crate) fn edit_level(text: &str, level: EvidenceLevel) -> Option<String> {
    let new_line = format!("level = \"{}\"", level.as_str());
    let header = |l: &str| l.trim_start().starts_with('[');
    let name_of = |l: &str| l.split('#').next().unwrap_or("").trim().to_string();
    let lines: Vec<&str> = text.lines().collect();
    let tables: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| header(l) && name_of(l) == "[evidence]").map(|(i, _)| i).collect();
    let other = lines.iter().any(|l| {
        let t = l.trim_start();
        let key = t.split(['=', ' ', '\t']).next().unwrap_or("");
        (header(l) && name_of(l) != "[evidence]" && name_of(l).trim_start_matches('[').starts_with("evidence"))
            || key == "evidence"
            || key.starts_with("evidence.")
    });
    if other || tables.len() > 1 {
        return None;
    }
    let Some(&start) = tables.first() else {
        let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        return Some(format!("{text}{sep}\n[evidence]\n{new_line}\n"));
    };
    let end = lines.iter().enumerate().skip(start + 1).find(|(_, l)| header(l)).map_or(lines.len(), |(i, _)| i);
    let is_level = |l: &str| l.trim_start().strip_prefix("level").is_some_and(|r| r.trim_start().starts_with('='));
    let found: Vec<usize> = (start + 1..end).filter(|&i| is_level(lines[i])).collect();
    let [at] = found[..] else { return None };
    let indent = &lines[at][..lines[at].len() - lines[at].trim_start().len()];
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    out[at] = format!("{indent}{new_line}");
    let nl = if text.ends_with('\n') { "\n" } else { "" };
    Some(out.join("\n") + nl)
}

/// Writes the key with the bounded edit: a temporary file in the same directory, checked by the
/// real loader, then a rename. Mode and owner stay.
fn write_key(path: &Path, level: EvidenceLevel) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let Some(new) = edit_level(&text, level) else {
        return Err(format!(
            "{} has an [evidence] shape this command does not change; it changed nothing. Add these two lines by hand:\n[evidence]\nlevel = \"{}\"",
            path.display(),
            level.as_str()
        ));
    };
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.level.tmp"));
    let res = replace_checked(path, &tmp, &new, &meta, level);
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Writes `new` to `tmp` with the mode and owner of `meta`, loads it, and renames it over `path`
/// only when the loader reads `level`.
fn replace_checked(path: &Path, tmp: &Path, new: &str, meta: &std::fs::Metadata, level: EvidenceLevel) -> Result<(), String> {
    std::fs::write(tmp, new).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    keep_owner(tmp, meta)?;
    let cfg = Config::load(Some(tmp)).map_err(|e| format!("the changed file does not load; nothing changed: {e:#}"))?;
    if cfg.evidence.level != level {
        return Err("the changed file does not give the new level; nothing changed".into());
    }
    std::fs::rename(tmp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

/// Gives `tmp` the mode and owner of `meta`. Not Unix: `set_configured` refuses before it gets here.
#[cfg(unix)]
fn keep_owner(tmp: &Path, meta: &std::fs::Metadata) -> Result<(), String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    std::fs::set_permissions(tmp, std::fs::Permissions::from_mode(meta.mode() & 0o7777)).map_err(|e| e.to_string())?;
    std::os::unix::fs::chown(tmp, Some(meta.uid()), Some(meta.gid())).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn keep_owner(_tmp: &Path, _meta: &std::fs::Metadata) -> Result<(), String> {
    Err(NO_OWNER_LINE.into())
}

/// The drop-in, mode 0644, the bytes of the packaged template.
fn write_dropin(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("conf.tmp");
    std::fs::write(&tmp, DROPIN)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644))?;
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review r1 f1: without `--config` the command reads the file it writes (when it exists), so
    /// `level` shows the level just set and `deep` goes to the `data_dir` of that file.
    #[test]
    fn without_config_the_command_reads_the_packaged_file_it_writes() {
        let dir = tempfile::tempdir().unwrap();
        let h = host(dir.path(), true);
        let other = dir.path().join("other");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(&h.config, format!("data_dir = {:?}\n", other.display().to_string())).unwrap();
        assert!(go(&Config::default(), &h, Some(LevelArg::Diagnose), 48, false).0);
        let (cfg, path) = resolve(&Config::default(), None, &h.config).unwrap();
        assert_eq!(path, h.config);
        let (ok, out, _) = go(&cfg, &h, None, 48, false);
        assert!(ok && out.contains("configured: diagnose"), "{out}");
        assert!(go(&cfg, &h, Some(LevelArg::Deep), 2, false).0);
        assert!(level_task::read_runtime(&other).is_some(), "deep goes to the data_dir of the file");
        let flag = Config { data_dir: dir.path().join("flag"), ..Config::default() };
        assert_eq!(resolve(&flag, None, &h.config).unwrap().0.data_dir, dir.path().join("flag"), "--data-dir wins");
        let missing = dir.path().join("none.toml");
        assert_eq!(resolve(&Config::default(), None, &missing).unwrap().0.evidence.level, EvidenceLevel::Basic);
    }

    const KEY: &str = "[evidence]\nlevel = \"diagnose\"";

    fn host(dir: &Path, root: bool) -> Host {
        let now = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        Host { root, config: dir.join("linkwatch.toml"), dropin: dir.join("d/50-evidence-diagnose.conf"), now }
    }

    fn go(cfg: &Config, h: &Host, level: Option<LevelArg>, hours: u32, off: bool) -> (bool, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = run(cfg, h, &Opts { level, hours, off }, &mut out, &mut err);
        (ok, String::from_utf8_lossy(&out).into_owned(), String::from_utf8_lossy(&err).into_owned())
    }

    /// Design §4.2: the bounded line edit. Other shapes change nothing.
    #[test]
    fn the_key_edit_changes_one_line_or_refuses() {
        let d = EvidenceLevel::Diagnose;
        let rows: [(&str, Option<&str>); 7] = [
            ("# my notes\n[web]\nenabled = true\n", Some("# my notes\n[web]\nenabled = true\n\n[evidence]\nlevel = \"diagnose\"\n")),
            ("", Some("\n[evidence]\nlevel = \"diagnose\"\n")),
            (
                "[evidence]\n  level = \"basic\" # was\n[web]\nenabled = true",
                Some("[evidence]\n  level = \"diagnose\"\n[web]\nenabled = true"),
            ),
            ("evidence = { level = \"basic\" }\n", None),
            ("evidence.level = \"basic\"\n", None),
            ("[evidence]\nlevel = \"basic\"\n[evidence]\nlevel = \"basic\"\n", None),
            ("[evidence]\n# no level line\n", None),
        ];
        for (text, want) in rows {
            assert_eq!(edit_level(text, d).as_deref(), want, "{text:?}");
        }
    }

    /// Design §4.3 and §4.4: root writes the key and the drop-in (the bytes of the template);
    /// `basic` removes it; without root nothing is written.
    #[test]
    fn diagnose_writes_the_key_and_the_dropin_and_basic_removes_it() {
        let dir = tempfile::tempdir().unwrap();
        let h = host(dir.path(), true);
        std::fs::write(&h.config, "# keep me\n[web]\nenabled = true\n").unwrap();
        let cfg = Config::default();
        let (ok, out, _) = go(&cfg, &h, Some(LevelArg::Diagnose), 48, false);
        assert!(ok, "{out}");
        assert!(out.contains(RESTART_LINE), "{out}");
        let text = std::fs::read_to_string(&h.config).unwrap();
        assert!(text.starts_with("# keep me\n") && text.ends_with(&format!("{KEY}\n")), "{text}");
        let template = include_bytes!("../../deploy/linkwatch.service.d/50-evidence-diagnose.conf");
        assert_eq!(std::fs::read(&h.dropin).unwrap(), template.to_vec(), "the CLI writes the template bytes");
        assert_eq!(Config::load(Some(&h.config)).unwrap().evidence.level, EvidenceLevel::Diagnose);
        assert!(go(&cfg, &h, Some(LevelArg::Basic), 48, false).0);
        assert!(!h.dropin.exists());
        assert_eq!(Config::load(Some(&h.config)).unwrap().evidence.level, EvidenceLevel::Basic);

        let user = host(dir.path(), false);
        let before = std::fs::read(&user.config).unwrap();
        let (ok, _, err) = go(&cfg, &user, Some(LevelArg::Diagnose), 48, false);
        assert!(!ok && err.contains("run with sudo"), "{err}");
        assert_eq!(std::fs::read(&user.config).unwrap(), before, "nothing written without root");
        assert!(!user.dropin.exists());
    }

    /// A shape the edit does not change: the file and the drop-in stay as they were.
    #[test]
    fn a_refused_shape_changes_nothing_and_prints_the_two_lines() {
        let dir = tempfile::tempdir().unwrap();
        let h = host(dir.path(), true);
        std::fs::write(&h.config, "evidence.level = \"basic\"\n").unwrap();
        let (ok, _, err) = go(&Config::default(), &h, Some(LevelArg::Diagnose), 48, false);
        assert!(!ok && err.contains(KEY), "{err}");
        assert_eq!(std::fs::read_to_string(&h.config).unwrap(), "evidence.level = \"basic\"\n");
        assert!(!h.dropin.exists());
    }

    /// Task 0578: an error of `deep` and `--off` names the setting of the data dir, never its
    /// path. A data dir that is a file fails also for root.
    #[test]
    fn no_error_of_deep_shows_the_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("private-data");
        std::fs::write(&file, "").unwrap();
        let h = host(dir.path(), false);
        for data_dir in [file, PathBuf::from("private-relative")] {
            let cfg = Config { data_dir, ..Config::default() };
            // A missing dir makes `--off` a success ("deep is not set"): only the write fails.
            let offs: &[bool] = if cfg.data_dir.is_absolute() { &[false, true] } else { &[false] };
            for &off in offs {
                let (ok, _, err) = go(&cfg, &h, Some(LevelArg::Deep), 2, off);
                assert!(!ok && err.contains(WHICH_DATA_DIR), "{err}");
                assert!(!err.contains(&cfg.data_dir.display().to_string()), "{err}");
            }
        }
        let denied = runtime_failure(std::io::ErrorKind::PermissionDenied.into());
        assert!(denied.contains("run with sudo") && denied.contains(WHICH_DATA_DIR), "{denied}");
    }

    /// `deep --hours N` writes the runtime file; 0 and 73 are refused, not cut; `--off` removes it.
    #[test]
    fn deep_writes_the_runtime_file_and_refuses_a_wrong_hour_count() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config { data_dir: dir.path().to_path_buf(), ..Config::default() };
        let h = host(dir.path(), false);
        for bad in [0, 73] {
            let (ok, _, err) = go(&cfg, &h, Some(LevelArg::Deep), bad, false);
            assert!(!ok && err.contains(&format!("hours must be 1 to 72, not {bad}")), "{err}");
            assert!(level_task::read_runtime(dir.path()).is_none());
        }
        assert!(go(&cfg, &h, Some(LevelArg::Deep), 2, false).0);
        let text = level_task::read_runtime(dir.path()).unwrap();
        assert_eq!(
            effective_level(EvidenceLevel::Basic, Some(&text), h.now),
            (EvidenceLevel::Deep, Some(h.now + chrono::Duration::hours(2)))
        );
        let (ok, out, _) = go(&cfg, &h, None, 48, false);
        assert!(ok && out.contains("configured: basic") && out.contains("deep asked until"), "{out}");
        assert!(out.contains("in force: not known, linkwatch is not running"), "{out}");
        assert!(go(&cfg, &h, Some(LevelArg::Deep), 48, true).0);
        assert!(level_task::read_runtime(dir.path()).is_none());
    }

    /// Task 0638: stop, start in the same session, then `level`. The `summary.json` of the first run
    /// stays; the second run is the one that counts.
    #[test]
    fn after_a_restart_that_continues_the_session_level_shows_the_level_in_force() {
        use lw_model::{Envelope, EventKind, EvidenceLevelEvent, LevelWhy, Record};
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config { data_dir: dir.path().to_path_buf(), ..Config::default() };
        let h = host(dir.path(), false);
        let session = dir.path().join("s1");
        std::fs::create_dir(&session).unwrap();
        let meta = serde_json::json!({"v": 1, "session": "s1", "started": h.now, "host": "h", "version": "0", "config": {}});
        std::fs::write(session.join(lw_store::META_FILE), meta.to_string()).unwrap();
        let beat = serde_json::json!({"ts": h.now, "boot_id": "b", "mono_ns": 0});
        std::fs::write(session.join(lw_store::HEARTBEAT_FILE), beat.to_string()).unwrap();
        std::fs::write(session.join(lw_store::SUMMARY_FILE), "{}").unwrap();
        let basic = EvidenceLevel::Basic;
        let level = || {
            EventKind::EvidenceLevel(EvidenceLevelEvent {
                level: basic,
                configured: basic,
                until: None,
                why: LevelWhy::Start,
                not_met: vec![],
            })
        };
        let events = [("run1", level()), ("run1", EventKind::Stop { reason: "signal".into() }), ("run2", level())];
        let line = |(seq, (run, ev)): (usize, &(&str, EventKind))| {
            let env = Envelope { v: 1, run: (*run).into(), seq: seq as u64, ts: h.now, mono_ns: 0, rec: Record::Event(ev.clone()) };
            serde_json::to_string(&env).unwrap() + "\n"
        };
        let file = session.join(lw_store::stream_file_name(lw_model::Stream::Events, h.now.date_naive()));
        for (lines, want) in [(2, "in force: not known, linkwatch is not running"), (3, "in force: basic")] {
            std::fs::write(&file, events[..lines].iter().enumerate().map(line).collect::<String>()).unwrap();
            let (ok, out, _) = go(&cfg, &h, None, 48, false);
            assert!(ok && out.contains(want), "{lines} lines: {out}");
        }
    }
}
