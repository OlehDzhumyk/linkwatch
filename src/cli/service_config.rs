//! Which configuration a command uses (task 0758). The one place that finds the file: `--config`
//! or `LINKWATCH_CONFIG`, else the file of the service, else the built-in defaults. `--data-dir`
//! replaces only the data folder.

use lw_config::Config;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// What a person does when they may not read the file (mode 0640, group linkwatch).
const DENIED_STEP: &str = if cfg!(windows) { "run the command as administrator" } else { "run the command with sudo" };

/// The file of the service, and how to open a configuration file. A test gives its own: never the file of the host,
/// and root, who may read each file, can ask what another user gets.
pub(crate) struct Service<'a> {
    pub(crate) path: &'a Path,
    pub(crate) open: fn(&Path) -> io::Result<()>,
}

impl Service<'static> {
    /// The path of the packaged unit (`deploy/linkwatch.service`).
    pub(crate) fn installed() -> Self {
        Self { path: Path::new("/etc/linkwatch/linkwatch.toml"), open }
    }
}

pub(crate) fn open(path: &Path) -> io::Result<()> {
    std::fs::File::open(path).map(|_| ())
}

/// The options of the command line. `config` holds `LINKWATCH_CONFIG` too (clap: the option wins).
pub(crate) struct Given<'a> {
    pub(crate) config: Option<&'a Path>,
    pub(crate) data_dir: Option<&'a Path>,
}

/// What a command takes from the configuration.
pub(crate) enum Need<'a> {
    /// The settings: without the file the result is wrong.
    Settings,
    /// Only the folder of the sessions; these are the session arguments. `--data-dir`, or arguments
    /// that name their folder without the data folder, give it without the file.
    Sessions(Vec<&'a str>),
}

impl Need<'_> {
    fn met_without_file(&self, given: &Given) -> bool {
        match self {
            Self::Settings => false,
            Self::Sessions(args) => given.data_dir.is_some() || (!args.is_empty() && args.iter().all(|a| names_its_folder(a))),
        }
    }
}

/// Does the session argument name the same folder for each data folder? Then a wrong path is "session
/// not found" and no error of the file. An id can be in the data folder that only the file names.
fn names_its_folder(arg: &str) -> bool {
    lw_session::session_path(Path::new("any-data-folder"), arg) == Path::new(arg)
}

/// Where the configuration comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// `--config` or `LINKWATCH_CONFIG`.
    Given(PathBuf),
    /// The file of the service.
    Service(PathBuf),
    /// The defaults: there is no file of the service (its path).
    NoFile(PathBuf),
    /// The defaults: this user may not read the file of the service, and the command does not need it.
    NotRead(PathBuf),
}

/// Finds the configuration. An error when the file of the service is there, cannot be read, and
/// the command needs it.
pub(crate) fn find(given: &Given, service: &Service, need: &Need) -> anyhow::Result<Source> {
    if let Some(p) = given.config {
        return Ok(Source::Given(p.to_path_buf()));
    }
    let path = service.path.to_path_buf();
    match (service.open)(&path) {
        Ok(()) => Ok(Source::Service(path)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Source::NoFile(path)),
        Err(e) if e.kind() == ErrorKind::PermissionDenied && need.met_without_file(given) => Ok(Source::NotRead(path)),
        Err(e) => Err(with_step(anyhow::anyhow!("cannot read config {}: {e}", path.display()), e.kind())),
    }
}

fn with_step(e: anyhow::Error, kind: ErrorKind) -> anyhow::Error {
    if kind == ErrorKind::PermissionDenied { anyhow::anyhow!("{e:#}; {DENIED_STEP}, or name another file with --config") } else { e }
}

impl Source {
    /// The configuration, with the folder of `--data-dir`. After an error `service.open` says if
    /// the file is closed, also for a file of `--config`.
    pub(crate) fn load(&self, given: &Given, service: &Service) -> anyhow::Result<Config> {
        let mut cfg = match self {
            Self::Given(p) | Self::Service(p) => Config::load(Some(p)).map_err(|e| match (service.open)(p) {
                Err(why) => with_step(e, why.kind()),
                Ok(()) => e,
            })?,
            Self::NoFile(_) | Self::NotRead(_) => Config::default(),
        };
        if let Some(d) = given.data_dir {
            cfg.data_dir = d.to_path_buf();
        }
        Ok(cfg)
    }

    /// The file that `level` edits: the one in use, or the file of the service.
    pub(crate) fn file(&self) -> &Path {
        match self {
            Self::Given(p) | Self::Service(p) | Self::NoFile(p) | Self::NotRead(p) => p,
        }
    }

    /// The first line of `run`.
    pub(crate) fn line(&self) -> String {
        let p = self.file().display();
        match self {
            Self::Given(_) => format!("config: {p} (from --config or LINKWATCH_CONFIG)"),
            Self::Service(_) => format!("config: {p} (the file of the service)"),
            Self::NoFile(_) => format!("config: the built-in defaults (there is no {p})"),
            Self::NotRead(_) => format!("config: the built-in defaults ({p}: permission denied)"),
        }
    }

    /// The note on stderr when a command goes on without a file that is there.
    pub(crate) fn note(&self) -> Option<String> {
        match self {
            Self::NotRead(p) => Some(format!(
                "note: cannot read config {}: permission denied. Its settings are not used; to use them, {DENIED_STEP}.",
                p.display()
            )),
            Self::Given(_) | Self::Service(_) | Self::NoFile(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "service_config_tests.rs"]
mod tests;
