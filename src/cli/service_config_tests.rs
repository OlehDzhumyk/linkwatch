//! Task 0758: each command class through the real arguments and a service file in a temporary
//! folder. No test reads `/etc` or `LINKWATCH_CONFIG` of the host.

use super::{DENIED_STEP, Given, Need, Service, Source, find, open};
use crate::{Cli, configure, dispatch};
use clap::builder::Resettable;
use clap::{ArgMatches, Command, CommandFactory, FromArgMatches};
use lw_config::Config;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/golden");
const SECRET: &str = "FAKESECRET-0123456789";

fn denied(_: &Path) -> io::Result<()> {
    Err(ErrorKind::PermissionDenied.into())
}

/// The arguments as the program reads them, without the variable of the host.
fn matches(args: &[&str]) -> ArgMatches {
    let cmd = Cli::command().mut_arg("config", |a| a.env(Resettable::Reset));
    cmd.try_get_matches_from(std::iter::once(&"linkwatch").chain(args)).unwrap()
}

fn cli(args: &[&str]) -> Cli {
    Cli::from_arg_matches(&matches(args)).unwrap()
}

/// What a command got, and all text that it printed before it started.
struct Got {
    cfg: Result<Config, String>,
    file: Option<PathBuf>,
    out: String,
    err: String,
}

fn run(args: &[&str], service: &Service) -> Got {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let res = configure(&cli(args), service, &mut out, &mut err);
    let file = res.as_ref().ok().map(|(_, f)| f.clone());
    let cfg = res.map(|(c, _)| c).map_err(|e| format!("{e:#}"));
    Got { cfg, file, out: String::from_utf8(out).unwrap(), err: String::from_utf8(err).unwrap() }
}

/// A folder with a file of the service.
fn with_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("linkwatch.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

fn data_dir_line(dir: &str) -> String {
    format!("data_dir = {dir:?}\n")
}

/// The defect of the task: the push goes to the address of the service file.
#[cfg(feature = "alerts")]
#[tokio::test]
async fn check_alert_test_sends_the_push_of_the_service_file() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap();
        sock.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    let (_dir, path) = with_file(&format!("[alerts]\nenabled = true\nwebhook_url = \"http://127.0.0.1:{port}/topic-fixture\"\n"));
    let args = ["check", "--alert-test"];
    let cfg = run(&args, &Service { path: &path, open }).cfg.unwrap();
    assert!(dispatch(cfg, cli(&args).cmd, &path).await.unwrap(), "the push went through");
    assert!(server.await.unwrap().starts_with("POST /topic-fixture "));
}

/// `analyze <id>` finds the session in the folder of the service file.
#[tokio::test]
async fn a_report_command_reads_the_sessions_of_the_service_file() {
    let (_dir, path) = with_file(&data_dir_line(GOLDEN));
    let args = ["analyze", "one-path-wifi"];
    let cfg = run(&args, &Service { path: &path, open }).cfg.unwrap();
    assert!(dispatch(cfg, cli(&args).cmd, &path).await.unwrap());
}

/// `web token` shows the token and the address of the service file.
#[test]
fn web_token_shows_the_address_of_the_service_file() {
    use crate::cli::web_token::{self, Host, Io, Opts};
    let (_dir, path) = with_file(&format!("[web]\nlisten = \"127.0.0.1:18099\"\ntoken = \"{SECRET}\"\n"));
    let cfg = run(&["web", "token"], &Service { path: &path, open }).cfg.unwrap();
    let host = Host { answer: |_| lw_check::web_access::UiAnswer::Linkwatch, hostname: || None, ..Host::system(&cfg) };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io { out: &mut out, err: &mut err, input: &mut io::empty() };
    assert!(web_token::run(&cfg.web, &Opts { new: false, yes: false, qr: false, quiet: false }, &host, &mut io));
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains(&format!("Token: {SECRET}")) && out.contains("http://127.0.0.1:18099/"), "{out}");
}

/// `config` prints the settings of the service file, and no secret.
#[test]
fn config_prints_the_service_file_without_its_secrets() {
    let text = format!(
        "[web]\ntoken = \"{SECRET}\"\n[alerts]\nwebhook_url = \"https://ntfy.example.com/{SECRET}\"\nbearer_token = \"{SECRET}\"\n"
    );
    let (_dir, path) = with_file(&(data_dir_line("/data-of-the-file") + &text));
    let got = run(&["config"], &Service { path: &path, open });
    let shown = crate::config_cmd::render(&got.cfg.unwrap(), false);
    assert!(shown.contains("/data-of-the-file"), "{shown}");
    assert!(![shown, got.out, got.err].concat().contains(SECRET));
}

/// `run` names the file on its first line, also when the file is not valid. No other command does.
#[test]
fn run_names_the_file_on_its_first_line() {
    let (dir, path) = with_file("");
    let (none, bad, own) = (dir.path().join("none.toml"), dir.path().join("bad.toml"), dir.path().join("own.toml"));
    std::fs::write(&bad, "no_such_key = 1\n").unwrap();
    std::fs::write(&own, "").unwrap();
    let line = |args: &[&str], path: &Path| run(args, &Service { path, open }).out;
    assert_eq!(line(&["run"], &path), format!("config: {} (the file of the service)\n", path.display()));
    assert_eq!(line(&["run"], &bad), format!("config: {} (the file of the service)\n", bad.display()));
    assert_eq!(line(&["run"], &none), format!("config: the built-in defaults (there is no {})\n", none.display()));
    let given = format!("config: {} (from --config or LINKWATCH_CONFIG)\n", own.display());
    assert_eq!(line(&["run", "--config", own.to_str().unwrap()], &path), given);
    assert_eq!(line(&["sessions"], &path), "");
}

/// `--config` wins over the service file and does not open it; `--data-dir` changes only the folder.
#[test]
fn the_options_win_over_the_service_file() {
    let (dir, path) = with_file(&(data_dir_line("/data-of-the-file") + "[web]\nlisten = \"127.0.0.1:18099\"\n"));
    let own = dir.path().join("own.toml");
    std::fs::write(&own, data_dir_line("/data-of-own")).unwrap();
    let own = own.to_str().unwrap();
    let service = Service { path: &path, open };
    let (default, listen) = (Config::default(), "127.0.0.1:18099".parse().ok());
    // The default folder in --data-dir is an option too: it wins.
    let default_dir = default.data_dir.to_str().unwrap();
    let rows: [(&[&str], &str, bool); 5] = [
        (&["check"], "/data-of-the-file", true),
        (&["check", "--data-dir", "/flag"], "/flag", true),
        (&["check", "--data-dir", default_dir], default_dir, true),
        (&["check", "--config", own], "/data-of-own", false),
        (&["check", "--config", own, "--data-dir", "/flag"], "/flag", false),
    ];
    for (args, data_dir, from_service) in rows {
        let cfg = run(args, &service).cfg.unwrap();
        assert_eq!(cfg.data_dir, Path::new(data_dir), "{args:?}");
        assert_eq!(cfg.web.listen, if from_service { listen } else { None }, "{args:?}");
    }
    let got = run(&["check", "--config", own], &Service { path: &path, open: denied });
    assert!(got.cfg.is_ok(), "the service file is not opened");
    assert_eq!(got.file.unwrap(), Path::new(own), "`level` edits the file of --config");
}

/// The variable of `--config` (its name is in testdata/compat/cli.txt): it wins over the service
/// file, and the option wins over it. A variable that cargo sets takes its place here.
#[test]
fn the_variable_wins_over_the_service_file_and_the_option_over_it() {
    let source = |args: &[&str]| {
        let cmd = Cli::command().mut_arg("config", |a| a.env("CARGO_MANIFEST_DIR"));
        let m = cmd.try_get_matches_from(args).unwrap();
        let c = Cli::from_arg_matches(&m).unwrap();
        let given = Given { config: c.config.as_deref(), data_dir: None };
        find(&given, &Service { path: Path::new("unused"), open: denied }, &Need::Settings).unwrap()
    };
    let variable = std::env::var_os("CARGO_MANIFEST_DIR").unwrap();
    assert_eq!(source(&["linkwatch", "check"]), Source::Given(variable.into()));
    assert_eq!(source(&["linkwatch", "check", "--config", "own"]), Source::Given("own".into()));
}

/// Without the file each command has the built-in defaults, without a word.
#[test]
fn without_the_file_the_defaults_apply() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("no-folder/linkwatch.toml");
    let service = Service { path: &path, open };
    let default = crate::config_cmd::render(&Config::default(), true);
    for args in [&["check"][..], &["sessions"], &["web", "token"], &["config"], &["calibrate"], &["level"], &["mark"]] {
        let got = run(args, &service);
        assert_eq!(crate::config_cmd::render(&got.cfg.unwrap(), true), default, "{args:?}");
        assert_eq!((got.out, got.err), (String::new(), String::new()), "{args:?}");
        assert_eq!(got.file.unwrap(), path, "{args:?}");
    }
}

/// No permission: the error names the file and the step. Only a report command that has its
/// folder from the arguments goes on, with a note.
#[test]
fn a_file_without_permission_is_an_error_or_a_note() {
    let path = Path::new("/service-fixture/linkwatch.toml");
    let service = Service { path, open: denied };
    let copied = format!("{GOLDEN}/one-path-wifi");
    let copied = copied.as_str();
    let errors: [&[&str]; 15] = [
        &["check"],
        &["check", "--alert-test"],
        &["check", "--data-dir", "/flag"],
        &["config"],
        &["calibrate"],
        &["run"],
        &["web", "token"],
        &["level"],
        &["mark"],
        &["sessions"],
        &["analyze"],
        &["support-report"],
        &["analyze", "a-session-id"],
        &["compare", copied, "a-session-id"],
        &["evidence", "outage-20260301T120000Z"],
    ];
    for args in errors {
        let e = run(args, &service).cfg.unwrap_err();
        assert!(e.contains("/service-fixture/linkwatch.toml") && e.contains(DENIED_STEP), "{args:?}: {e}");
    }
    assert_eq!(DENIED_STEP.contains("sudo"), !cfg!(windows));
    let notes: [&[&str]; 6] = [
        &["analyze", copied],
        &["compare", copied, copied],
        &["support-report", copied],
        &["evidence", copied, "outage-20260301T120000Z"],
        &["sessions", "--data-dir", "/flag"],
        &["analyze", "a-session-id", "--data-dir", "/flag"],
    ];
    for args in notes {
        let got = run(args, &service);
        assert!(got.cfg.is_ok(), "{args:?}");
        assert!(got.err.contains("/service-fixture/linkwatch.toml") && got.err.contains(DENIED_STEP), "{args:?}: {}", got.err);
        assert_eq!(got.out, "", "{args:?}: the report on stdout stays clean");
    }
}

/// A file that does not parse is an error for each command, also for a copied session, and no text
/// has a value of the file.
#[test]
fn a_bad_file_is_an_error_without_its_values() {
    let copied = format!("{GOLDEN}/one-path-wifi");
    for text in [format!("[alerts]\nbearer_token = \"{SECRET}\n"), format!("[web]\ntoken = [\"{SECRET}\"]\n")] {
        let (_dir, path) = with_file(&text);
        for args in
            [&["check"][..], &["run"], &["config"], &["web", "token"], &["mark"], &["analyze", &copied], &["sessions", "--data-dir", "x"]]
        {
            let got = run(args, &Service { path: &path, open });
            let e = got.cfg.unwrap_err();
            assert!(e.contains(&path.display().to_string()) && e.contains("line 2"), "{args:?}: {e}");
            assert!(![e, got.out, got.err].concat().contains(SECRET), "{args:?}");
        }
    }
}

/// The text between `before` and `after` (empty: the end of the line) in a line of a file of the repository. `$etc` has its
/// value in the script.
fn text_in(file: &str, before: &str, after: &str) -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    let etc = text.lines().find_map(|l| l.strip_prefix("etc=$root")).unwrap_or("$etc");
    let text = text.replace("$etc", etc);
    let found = text.lines().find_map(|l| {
        let rest = l.trim_start().strip_prefix(before)?;
        if after.is_empty() { Some(rest) } else { rest.split_once(after).map(|(path, _)| path) }
    });
    found.unwrap_or_else(|| panic!("{file}: no line with {before:?} and {after:?}")).to_owned()
}

/// Review 0758 f1: the commands read the file that the unit gives to the service and that each
/// package and `deploy/install.sh` install. A wrong path gives the defaults without a word.
#[test]
fn the_service_file_is_the_one_of_the_unit_and_the_packages() {
    let service = Service::installed();
    let rows = [
        ("deploy/linkwatch.service", "ExecStart=/usr/local/bin/linkwatch --config ", " run"),
        ("deploy/install.sh", "install -m 0640 -g linkwatch \"$conf\" ", ""),
        ("deploy/install.sh", "/usr/local/bin/linkwatch --config ", " web token"),
        ("packaging/stage.sh", "install -D -m 0640 \"$root/packaging/linkwatch.toml\" \"$stage", "\""),
        ("packaging/build-deb.sh", "printf '", "\\n"),
        ("packaging/deb/postinst", "if [ -f \"", "\""),
        ("packaging/deb/postinst", "\"$root/usr/bin/linkwatch\" --config \"", "\""),
        ("packaging/rpm/pre.sh", "conf=$root", ""),
        ("packaging/rpm/post.sh", "conf=$root", ""),
        ("packaging/rpm/linkwatch.spec", "%config(noreplace) %attr(0640,root,root) ", ""),
    ];
    for (file, before, after) in rows {
        assert_eq!(Path::new(&text_in(file, before, after)), service.path, "{file}");
    }
}

/// The names of all commands that a person can type below `cmd`, for example `web home on`.
fn all_commands(cmd: &Command, name: &str, out: &mut Vec<String>) {
    for sub in cmd.get_subcommands() {
        let name = format!("{name} {}", sub.get_name()).trim_start().to_owned();
        all_commands(sub, &name, out);
        if !sub.is_subcommand_required_set() {
            out.push(name);
        }
    }
}

/// The name of the command in `args`, as in [`all_commands`].
fn command_name(args: &[&str]) -> String {
    let (mut m, mut names) = (&matches(args), Vec::new());
    while let Some((name, sub)) = m.subcommand() {
        names.push(name);
        m = sub;
    }
    names.join(" ")
}

/// Review 0758 f2: each command that needs the settings stops at a closed service file, also with
/// `--data-dir`. The others stop only without it. A command without a row makes the test red.
#[test]
fn each_command_has_its_need_of_the_service_file() {
    let (settings, sessions) = (true, false);
    let rows: [(&[&str], bool); 23] = [
        (&["run"], settings),
        (&["check"], settings),
        (&["config"], settings),
        (&["calibrate"], settings),
        (&["level"], settings),
        (&["mark"], settings),
        (&["web", "open"], settings),
        (&["web", "token"], settings),
        (&["web", "approve"], settings),
        (&["web", "revoke", "--all"], settings),
        (&["web", "devices"], settings),
        (&["web", "guests"], settings),
        (&["web", "home"], settings),
        (&["web", "home", "on"], settings),
        (&["web", "home", "off"], settings),
        (&["web", "home", "everyone", "on"], settings),
        (&["web", "home", "everyone", "off"], settings),
        (&["sessions"], sessions),
        (&["analyze"], sessions),
        (&["compare", "id-1", "id-2"], sessions),
        (&["support-report"], sessions),
        (&["evidence"], sessions),
        (&["evidence", "id-1", "outage-20260301T120000Z"], sessions),
    ];
    let mut all = Vec::new();
    all_commands(&Cli::command(), "", &mut all);
    all.sort();
    let mut named: Vec<_> = rows.iter().map(|(args, _)| command_name(args)).collect();
    named.sort();
    named.dedup();
    assert_eq!(named, all, "each command has a row");
    let service = Service { path: Path::new("/service-fixture/linkwatch.toml"), open: denied };
    for (args, needs_settings) in rows {
        let e = run(args, &service).cfg.unwrap_err();
        assert!(e.contains("/service-fixture/linkwatch.toml") && e.contains(DENIED_STEP), "{args:?}: {e}");
        let with_dir = run(&[args, &["--data-dir", "/flag"]].concat(), &service).cfg;
        assert_eq!(with_dir.is_err(), needs_settings, "{args:?} --data-dir /flag");
        if let Err(e) = with_dir {
            assert!(e.contains("/service-fixture/linkwatch.toml") && e.contains(DENIED_STEP), "{args:?}: {e}");
        }
    }
}

/// Review 0758 f3: a service file that is there and does not open for another reason is an error
/// for each command, also when the command needs only the sessions. `sudo` does not help.
#[test]
fn another_open_error_is_an_error_without_the_sudo_step() {
    let service = Service { path: Path::new("/service-fixture/linkwatch.toml"), open: |_| Err(io::Error::other("fixture fault")) };
    let copied = format!("{GOLDEN}/one-path-wifi");
    for args in [&["check"][..], &["web", "token"], &["sessions", "--data-dir", "/flag"], &["analyze", &copied]] {
        let e = run(args, &service).cfg.unwrap_err();
        assert_eq!(e, "cannot read config /service-fixture/linkwatch.toml: fixture fault", "{args:?}");
    }
}

/// Review 0758 f3: a closed file of `--config` has the `sudo` step too; a file that is not there
/// has none. The path does not exist, so the test does not depend on the rights of root.
#[test]
fn a_closed_config_option_names_the_sudo_step() {
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("own.toml");
    let own = own.to_str().unwrap();
    let error = |open| run(&["check", "--config", own], &Service { path: Path::new("unused"), open }).cfg.unwrap_err();
    let (closed, missing) = (error(denied), error(open));
    assert!(closed.contains(own) && closed.contains(DENIED_STEP), "{closed}");
    assert!(missing.contains(own) && !missing.contains(DENIED_STEP), "{missing}");
}

/// Review 0758 f6: the service file is closed. A wrong path of a copied session is "session not
/// found"; a right path gives the report; without a path the command needs the file.
#[tokio::test]
async fn a_wrong_path_of_a_copied_session_is_not_an_error_of_the_service_file() {
    let service = Service { path: Path::new("/service-fixture/linkwatch.toml"), open: denied };
    let (right, wrong) = (format!("{GOLDEN}/one-path-wifi"), format!("{GOLDEN}/no-such-session"));
    let (right, wrong) = (right.as_str(), wrong.as_str());
    let not_found: [&[&str]; 4] = [&["analyze", wrong], &["compare", right, wrong], &["compare", wrong, wrong], &["support-report", wrong]];
    for args in not_found {
        let cfg = run(args, &service).cfg.unwrap_or_else(|e| panic!("{args:?}: {e}"));
        let e = dispatch(cfg, cli(args).cmd, service.path).await.unwrap_err().to_string();
        assert!(e.starts_with("session not found: ") && e.ends_with(wrong), "{args:?}: {e}");
    }
    // The current folder of a test is the one of the package.
    for found in [right, "testdata/golden/one-path-wifi", "./testdata/golden/one-path-wifi"] {
        let cfg = run(&["analyze", found], &service).cfg.unwrap_or_else(|e| panic!("{found}: {e}"));
        assert!(dispatch(cfg, cli(&["analyze", found]).cmd, service.path).await.unwrap(), "{found}: the report");
    }
    // An id, also as `./id`, can be in the data folder that only the file names.
    let needs_file: [&[&str]; 5] =
        [&["analyze"], &["support-report"], &["analyze", "id-1"], &["analyze", "./id-1"], &["compare", wrong, "id-1"]];
    for args in needs_file {
        let e = run(args, &service).cfg.unwrap_err();
        assert!(e.starts_with("cannot read config ") && !e.contains("not found"), "{args:?}: {e}");
    }
}
