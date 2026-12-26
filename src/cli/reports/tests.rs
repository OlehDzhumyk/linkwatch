//! The report commands on the synthetic sessions of the repository: what a person reads first.

#[cfg(unix)]
use super::list_sessions;
use super::{analyze_text, compare_text, support_report_text};
use lw_config::Config;
use lw_session::access::{self, Probe};
use lw_support_report::{RedactionLevel, SupportFormat, SupportOpts};
use std::path::Path;

/// The headline of `synthetic-dual-path`.
const HEADLINE: &str =
    "All paths reached the router but failed beyond it — the answers of the ISP hop do not show whether the line or the internet failed.";

/// The synthetic sessions as the data folder: a session argument is then a session id.
fn config() -> Config {
    Config { data_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/golden").into(), ..Default::default() }
}

fn first_lines(text: &str, n: usize) -> Vec<&str> {
    text.lines().take(n).collect()
}

#[test]
fn analyze_starts_with_the_period_and_the_headline() {
    let out = analyze_text(&config(), Some("synthetic-dual-path".into()), None, false, false).unwrap();
    let period = "Period: 2026-01-15 10:00:00 – 2026-01-15 10:09:59 (0.2 h, times in UTC)";
    assert_eq!(first_lines(&out, 5), ["# linkwatch report", "", period, "", HEADLINE]);
}

/// ADR 0010: one Wi-Fi path names a layer, and the sentence says what it cannot exclude.
#[test]
fn analyze_of_one_path_names_the_layer_and_keeps_the_router_open() {
    let out = analyze_text(&config(), Some("one-path-wifi".into()), None, false, false).unwrap();
    let headline = "On the one path the router and the provider answered, but internet targets timed out. \
                    With one path, the router itself is not excluded.";
    assert_eq!(out.lines().nth(4), Some(headline));
}

#[test]
fn compare_starts_with_the_network_match() {
    let sessions = vec!["synthetic-dual-path".into(), "synthetic-three-paths".into()];
    let out = compare_text(&config(), sessions, 2.0, false, false).unwrap();
    let network = "- All 2 sessions are probably from the same network, but the router MAC is not known in at least one of them \
                   (same gateway IP, subnet (gateway MAC unknown)).";
    assert_eq!(first_lines(&out, 5), ["# linkwatch comparison report", "", "## Findings", "", network]);
}

/// Review 0555 r2 f1: with several sessions, the error names the argument that does not exist.
#[test]
fn a_missing_session_is_named_by_its_argument() {
    let good = || "synthetic-dual-path".to_string();
    for missing in ["no-such-session", "/no/such/session"] {
        let both = || vec![good(), missing.to_string()];
        let opts = SupportOpts::default();
        let errors = [
            analyze_text(&config(), Some(missing.into()), None, false, false),
            compare_text(&config(), both(), 2.0, false, false),
            support_report_text(&config(), both(), &opts, SupportFormat::Text, None, false),
        ];
        for e in errors.map(|r| r.unwrap_err().to_string()) {
            assert!(e.starts_with("session not found: ") && e.ends_with(missing), "{e}");
        }
    }
}

/// Task 0560 (review 0556 f2): the errors for a session that is not there name the setting of the
/// data folder, not its path. Rows: no session of that id; no session at all.
#[test]
fn a_session_error_has_no_data_folder_path() {
    let d = tempfile::tempdir().unwrap();
    let cfg = Config { data_dir: d.path().join("lw-anna"), ..Default::default() };
    let opts = SupportOpts::default();
    let missing = || Some("no-such-session".to_string());
    let errors = [
        analyze_text(&cfg, missing(), None, false, false),
        compare_text(&cfg, missing().into_iter().collect(), 2.0, false, false),
        support_report_text(&cfg, missing().into_iter().collect(), &opts, SupportFormat::Text, None, false),
        analyze_text(&cfg, None, None, false, false),
        support_report_text(&cfg, vec![], &opts, SupportFormat::Text, None, false),
    ];
    for e in errors.map(|r| r.unwrap_err().to_string()) {
        assert!(!e.contains("lw-anna") && !e.contains(&d.path().display().to_string()), "{e}");
        assert!(e.contains("`data_dir` in the config or --data-dir"), "{e}");
    }
}

#[test]
fn support_report_starts_with_the_recipient_the_readiness_and_the_headline() {
    let sessions = vec!["synthetic-dual-path".into()];
    let out = support_report_text(&config(), sessions, &SupportOpts::default(), SupportFormat::Text, None, false).unwrap();
    let title = "Network Connection Diagnostic Report — ISP Escalation";
    let readiness = "Evidence readiness: Low confidence / preliminary (ISP Support)";
    assert_eq!(first_lines(&out, 4), [title, readiness, "", HEADLINE]);
}

/// Task 0763: without `--redact` the level depends on the reader, in each format; with it the
/// level is the chosen one. The session has a point name.
#[test]
fn support_report_without_redact_names_no_point_to_a_reader_outside_the_home() {
    use clap::{Parser as _, ValueEnum as _};
    use lw_support_report::Audience::{Admin, Isp, Landlord};
    let data = tempfile::tempdir().unwrap();
    let session = data.path().join("synthetic-dual-path");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden/synthetic-dual-path"), &session);
    let meta_file = session.join("meta.json");
    let mut meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&meta_file).unwrap()).unwrap();
    (meta["point"], meta["note"]) = ("Lynx Attic".into(), "Lynx Attic, router 192.168.77.1".into());
    std::fs::write(&meta_file, meta.to_string()).unwrap();
    let cfg = Config { data_dir: data.path().into(), ..Default::default() };
    // (reader, `--redact`, the report shows the names)
    let rows = [
        (Isp, None, false),
        (Landlord, None, false),
        (Admin, None, true),
        (Isp, Some("standard"), true),
        (Landlord, Some("none"), true),
        (Admin, Some("strict"), false),
    ];
    for (reader, redact, shows) in rows {
        for format in [SupportFormat::Text, SupportFormat::Md, SupportFormat::Html, SupportFormat::Json] {
            let name = reader.to_possible_value().unwrap().get_name().to_string();
            let mut line = vec!["linkwatch", "support-report", "--audience", &name];
            line.extend(redact.iter().flat_map(|level| ["--redact", *level]));
            let crate::Cmd::SupportReport { audience, redact: level, .. } = crate::Cli::try_parse_from(&line).unwrap().cmd else {
                panic!("{line:?}: another command");
            };
            let opts = SupportOpts { audience, redaction: level, ..Default::default() };
            let out = support_report_text(&cfg, vec![], &opts, format, None, false).unwrap();
            let seen = ["Lynx", "192.168.77"].map(|v| out.contains(v));
            if !shows {
                assert_eq!(seen, [false; 2], "{line:?} {format:?}: {out}");
            } else if format != SupportFormat::Text {
                assert_eq!(seen, [true; 2], "{line:?} {format:?}: {out}"); // the ticket text has no notes
            }
        }
    }
}

/// Two guests and the owner fingerprint of a guests file: none of these strings may reach a pack.
const OWNER_FP: &str = "0123456789abcdef";
const GUESTS: [(&str, &str); 2] = [
    ("guest-tablet-k7mq", "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"),
    ("guest-phone-x2pd", "60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752"),
];

fn guests_file() -> String {
    let mut text = format!("version = 1\nowner = \"{OWNER_FP}\"\n");
    for (name, hash) in GUESTS {
        text += &format!("\n[[credential]]\nname = \"{name}\"\nkind = \"view\"\nsecret_sha256 = \"{hash}\"\n");
        text += "created = \"2026-12-20T18:00:00Z\"\nmade_by = \"scan\"\n";
    }
    text
}

/// The private values of the home network record `testdata/compat/web-home-v1.toml`, and its name.
const HOME: [&str; 4] = ["TestNet", "00:00:5e:00:53:01", "dddddddddddddddd", "web-home"];

/// G10 (tasks 0443, 0455 and 0570, docs/design/web-pairing.md §12): a data folder with a
/// `web-guests.toml` and a `web-home.toml` gives a support pack with no guest name, hash, owner
/// fingerprint, SSID or router MAC of these files, in any format. The test runs the pack entry that reads the data folder, with no session argument.
#[test]
fn g10_the_web_files_in_the_data_folder_never_reach_the_pack() {
    let data = tempfile::tempdir().unwrap();
    let session = data.path().join("synthetic-dual-path");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden/synthetic-dual-path"), &session);
    let home = include_str!("../../../testdata/compat/web-home-v1.toml");
    assert!(HOME.iter().all(|v| home.contains(v) || *v == "web-home"), "the fixture has other values");
    // The data folder holds the files; a copy in the session folder is the worst case.
    for dir in [data.path(), session.as_path()] {
        std::fs::write(dir.join("web-guests.toml"), guests_file()).unwrap();
        std::fs::write(dir.join("web-home.toml"), home).unwrap();
    }
    let cfg = Config { data_dir: data.path().into(), ..Default::default() };
    let mut secrets = vec![OWNER_FP, "web-guests", "secret_sha256"];
    secrets.extend(HOME);
    secrets.extend(GUESTS.iter().flat_map(|(name, hash)| [*name, *hash, &hash[..16]]));
    for format in [SupportFormat::Text, SupportFormat::Md, SupportFormat::Html, SupportFormat::Json] {
        for redaction in [RedactionLevel::None, RedactionLevel::Standard, RedactionLevel::Strict] {
            let opts = SupportOpts { redaction: Some(redaction), ..Default::default() };
            let out = support_report_text(&cfg, vec![], &opts, format, None, false).unwrap();
            assert!(out.contains("Network Connection Diagnostic Report"), "{format:?}: not a pack: {out:.200}");
            for secret in &secrets {
                assert!(!out.contains(secret), "{format:?} {redaction:?}: the pack holds {secret}");
            }
        }
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, to.join(p.file_name().unwrap())).unwrap();
    }
}

/// A planted note of a mark: it must reach only an `admin` pack.
const MARK_NOTE: &str = "PLANTED-MARK-NOTE";

/// A copy of `synthetic-dual-path` as the data folder, with one mark of the CLI at 10:05:00 UTC.
fn data_with_mark() -> (tempfile::TempDir, Config) {
    let data = tempfile::tempdir().unwrap();
    let session = data.path().join("synthetic-dual-path");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden/synthetic-dual-path"), &session);
    let line = format!(
        "{{\"v\":1,\"run\":\"synthetic-run\",\"seq\":5000,\"ts\":\"2026-01-15T10:05:00.000Z\",\"mono_ns\":300000000000,\
         \"type\":\"event\",\"kind\":\"mark\",\"id\":\"m-20260115T100500Z-ab12\",\"at\":\"2026-01-15T10:05:00Z\",\
         \"source\":\"cli\",\"note\":\"{MARK_NOTE}\"}}\n"
    );
    let events = session.join("events-20260115.jsonl");
    let mut text = std::fs::read_to_string(&events).unwrap();
    text.push_str(&line);
    std::fs::write(&events, text).unwrap();
    let cfg = Config { data_dir: data.path().into(), ..Default::default() };
    (data, cfg)
}

/// Review 0428 r1 f3: `linkwatch analyze` (the Markdown report) lists the marks in a table "Marks",
/// with no note.
#[test]
fn analyze_lists_the_marks_in_a_table_without_the_note() {
    let (_data, cfg) = data_with_mark();
    let out = analyze_text(&cfg, None, None, false, false).unwrap();
    assert!(out.contains("## Marks \"bad now\""), "{out}");
    assert!(out.contains("| 2026-01-15 10:05:00 | CLI |"), "{out}");
    assert!(!out.contains(MARK_NOTE), "the Markdown report holds no note");
}

/// Review 0428 r1 follow-up: `linkwatch support-report` carries the marks; the note reaches only
/// the `admin` pack, in every format.
#[test]
fn support_report_carries_the_marks_and_the_note_only_in_an_admin_pack() {
    use lw_support_report::Audience;
    let (_data, cfg) = data_with_mark();
    for format in [SupportFormat::Text, SupportFormat::Md, SupportFormat::Html, SupportFormat::Json] {
        for audience in [Audience::Isp, Audience::Landlord, Audience::Admin] {
            let opts = SupportOpts { audience, ..Default::default() };
            let out = support_report_text(&cfg, vec![], &opts, format, None, false).unwrap();
            assert!(out.contains("2026-01-15 10:05:00") || out.contains("2026-01-15T10:05:00Z"), "{format:?} {audience:?}: no mark: {out}");
            assert_eq!(out.contains(MARK_NOTE), audience == Audience::Admin, "{format:?} {audience:?}: the note");
        }
    }
}

pub(in crate::cli) const PROBE: Probe = Probe { is_dir: |d| !not_searched(d) && d.is_dir(), read: probe, look };

thread_local! {
    /// This test plays a user who may not search the current folder. A real change of the current
    /// folder would change it for every test of the process.
    static CLOSED_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The system finds nothing for an empty path, so that is no question of rights.
fn not_searched(path: &Path) -> bool {
    CLOSED_HERE.get() && path.is_relative() && !path.as_os_str().is_empty()
}

fn look(path: &Path) -> std::io::Result<()> {
    if not_searched(path) { Err(std::io::ErrorKind::PermissionDenied.into()) } else { (access::SYSTEM.look)(path) }
}

/// What a user gets who is not root: a folder of mode 0000, and all in it, cannot be read. CI runs
/// the tests as root, and root reads it; the real [`access::probe`] decides the rest.
fn probe(dir: &Path) -> std::io::Result<()> {
    if not_searched(dir) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let closed = |d: &Path| std::fs::metadata(d).is_ok_and(|m| m.permissions().mode() & 0o777 == 0);
        if dir.ancestors().any(closed) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
    }
    access::probe(dir)
}

/// A folder of mode 0000 until the end of the test: the clean-up must read it.
#[cfg(unix)]
struct Closed<'a>(&'a Path);

#[cfg(unix)]
impl<'a> Closed<'a> {
    fn new(dir: &'a Path) -> Self {
        set_mode(dir, 0o000);
        Self(dir)
    }
}

#[cfg(unix)]
impl Drop for Closed<'_> {
    fn drop(&mut self) {
        set_mode(self.0, 0o700);
    }
}

#[cfg(unix)]
fn set_mode(dir: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The output of `sessions` and its error.
#[cfg(unix)]
fn sessions_of(cfg: &Config) -> (String, Option<String>) {
    let mut out = Vec::new();
    let error = list_sessions(cfg, &mut out).err().map(|e| e.to_string());
    (String::from_utf8(out).unwrap(), error)
}

/// The newest session of [`two_sessions`].
#[cfg(unix)]
const NEWEST: &str = "20260116T100000Z";

/// A data folder with the sessions `20260115T100000Z` and [`NEWEST`].
#[cfg(unix)]
fn two_sessions() -> (tempfile::TempDir, Config) {
    let data = tempfile::tempdir().unwrap();
    for (name, day) in [("20260115T100000Z", "2026-01-15"), (NEWEST, "2026-01-16")] {
        let dir = data.path().join(name);
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden/synthetic-dual-path"), &dir);
        let meta = std::fs::read_to_string(dir.join("meta.json")).unwrap();
        std::fs::write(dir.join("meta.json"), meta.replace("2026-01-15", day)).unwrap();
    }
    let cfg = Config { data_dir: data.path().into(), ..Default::default() };
    (data, cfg)
}

/// Task 0524: a user without rights reads "permission denied" and how to get them, not an empty
/// list and not "not found". Rows: the data folder is closed; one session of two is closed.
#[cfg(unix)]
#[test]
fn a_folder_that_the_user_may_not_read_is_permission_denied() {
    let (data, cfg) = two_sessions();
    let opts = SupportOpts::default();
    let named = || Some(NEWEST.to_string());
    let both = || vec!["20260115T100000Z".to_string(), NEWEST.to_string()];
    let path = data.path().join(NEWEST);
    for (closed, listed) in [(data.path(), 0), (path.as_path(), 1)] {
        let _closed = Closed::new(closed);
        let errors = [
            analyze_text(&cfg, None, None, false, false),
            analyze_text(&cfg, named(), None, false, false),
            compare_text(&cfg, both(), 2.0, false, false),
            support_report_text(&cfg, vec![], &opts, SupportFormat::Text, None, false),
            support_report_text(&cfg, vec![path.display().to_string()], &opts, SupportFormat::Text, None, false),
        ];
        let (out, error) = sessions_of(&cfg);
        assert_eq!(out.lines().count(), listed, "the sessions that can be read: {out}");
        let texts = errors.map(|r| r.unwrap_err().to_string());
        for e in texts.iter().chain(&error) {
            assert!(e.starts_with("permission denied: run with sudo, or as a member of the linkwatch group"), "{e}");
        }
        assert!(error.is_some(), "`sessions` exits with an error");
    }
    // Readable again: no error.
    let (out, error) = sessions_of(&cfg);
    assert_eq!((out.lines().count(), error), (2, None));
    // A missing data folder is no permission problem.
    let gone = Config { data_dir: data.path().join("gone"), ..Default::default() };
    assert_eq!(sessions_of(&gone), (String::new(), None));
}

/// Task 0608: an argument that names no session never gives a report on the data folder or on a
/// folder beside it. Each argument with the current folder open and closed, then with the data
/// folder closed too, for each command.
#[cfg(unix)]
#[test]
fn an_argument_that_names_no_session_never_gives_a_report_on_the_data_folder() {
    const FOUND: &str = "";
    const DENIED: &str = "permission denied: run with sudo";
    const NOT_THERE: &str = "session not found: no such folder, and no such id";
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    for name in ["synthetic-dual-path", "synthetic-three-paths"] {
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden").join(name), &data.join(name));
    }
    for dir in [data.join("x"), tmp.path().join("lw-0608")] {
        std::fs::create_dir(dir).unwrap();
    }
    let absolute = data.join("synthetic-dual-path").display().to_string();
    let cfg = Config { data_dir: data.clone(), ..Default::default() };
    // Argument; then the current folder: open, closed. `None`: an open folder without a session is
    // not part of the task.
    let rows = [
        ("synthetic-dual-path", [Some(FOUND); 2]),
        ("synthetic-dual-path/", [Some(FOUND); 2]),
        ("./synthetic-dual-path", [Some(FOUND); 2]),
        (absolute.as_str(), [Some(FOUND); 2]),
        ("", [Some(NOT_THERE); 2]),
        (".", [None, Some(DENIED)]),
        ("./", [None, Some(DENIED)]),
        ("./.", [None, Some(DENIED)]),
        ("..", [None, Some(DENIED)]),
        ("x/..", [Some(NOT_THERE), Some(DENIED)]),
        ("../lw-0608", [Some(NOT_THERE), Some(DENIED)]),
    ];
    // Each command, and a text that only a report on the real session has.
    let commands = |arg: &str| {
        let (opts, both) = (SupportOpts::default(), vec![arg.to_string(), "synthetic-three-paths".to_string()]);
        [
            ("analyze", HEADLINE, analyze_text(&cfg, Some(arg.into()), None, false, false)),
            ("compare", "All 2 sessions are probably from the same network", compare_text(&cfg, both, 2.0, false, false)),
            ("support-report", HEADLINE, support_report_text(&cfg, vec![arg.into()], &opts, SupportFormat::Text, None, false)),
        ]
    };
    let mut wrong = Vec::new();
    let mut check = |arg: &str, want: &str, folders: &str| {
        for (command, report, got) in commands(arg) {
            let ok = match &got {
                Ok(text) => want == FOUND && text.contains(report),
                Err(e) => want != FOUND && e.to_string().starts_with(want) && e.to_string().ends_with(&format!(": {arg}")),
            };
            if !ok {
                let got = got.map_or_else(|e| e.to_string(), |text| format!("a report: {text:.80}"));
                wrong.push(format!("{command} {arg:?}, {folders}: {got:?}, not {want:?}"));
            }
        }
    };
    for (i, folders) in ["current folder open", "current folder closed"].into_iter().enumerate() {
        CLOSED_HERE.set(i == 1);
        for (arg, wants) in &rows {
            if let Some(want) = wants[i] {
                check(arg, want, folders);
            }
        }
        let _closed = Closed::new(&data);
        for (arg, _) in rows.iter().filter(|(_, wants)| wants[i].is_some()) {
            check(arg, DENIED, &format!("{folders}, data folder closed"));
        }
    }
    CLOSED_HERE.set(false);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The real question to the system. A user that is not root gets an error for mode 0000; root
/// reads the folder. Both are asserted, so the test says something on every host.
#[cfg(unix)]
#[test]
fn the_real_probe_sees_mode_0000_unless_root_asks() {
    use std::os::unix::fs::MetadataExt;
    let d = tempfile::tempdir().unwrap();
    let root = std::fs::metadata(d.path()).unwrap().uid() == 0;
    let _closed = Closed::new(d.path());
    let kind = access::probe(d.path()).err().map(|e| e.kind());
    assert_eq!(kind, (!root).then_some(std::io::ErrorKind::PermissionDenied));
}
