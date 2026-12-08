//! `linkwatch web token` (task 0440, docs/design/web-token.md §5, §8; state table in
//! `tasks/0440-*.md`, round 2b). File I/O in a temporary directory, no netlink: the host facts are
//! fakes.

use super::*;
use lw_check::web_access::UiAnswer;
use lw_config::credentials::{self, FileToken, Secret};
use std::net::Ipv4Addr;

const OLD: &str = "oldoldoldoldoldoldoldoldol";
const CONFIG_TOKEN: &str = "config-token-0123456789";
const CREATED: &str = "2026-12-08T10:00:00Z";

fn linkwatch(_: SocketAddr) -> UiAnswer {
    UiAnswer::Linkwatch
}
fn other(_: SocketAddr) -> UiAnswer {
    UiAnswer::Other
}
fn nothing(_: SocketAddr) -> UiAnswer {
    UiAnswer::Nothing
}
/// A service that still listens on this computer only: loopback answers (also when asked as
/// `0.0.0.0`, as `ui_answers` does), a LAN address does not.
fn loopback_only(a: SocketAddr) -> UiAnswer {
    if a.ip().is_loopback() || a.ip().is_unspecified() { UiAnswer::Linkwatch } else { UiAnswer::Nothing }
}
fn too_slow(_: SocketAddr) -> UiAnswer {
    UiAnswer::Unknown
}
fn two_ifaces() -> Vec<(String, Ipv4Addr)> {
    vec![("eth0".into(), Ipv4Addr::new(192, 0, 2, 10)), ("wlan0".into(), Ipv4Addr::new(192, 0, 2, 11))]
}
fn box_name() -> Option<String> {
    Some("monitor".into())
}
fn no_group() -> Result<Option<u32>, String> {
    Ok(None)
}
fn group_missing() -> Result<Option<u32>, String> {
    Err("the group linkwatch does not exist".into())
}
fn now() -> String {
    CREATED.into()
}
fn denied(_: &Path, _: &str, _: Option<u32>) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
}
fn no_access(p: &Path) -> FileToken {
    FileToken::NoAccess(format!("cannot read {}: permission denied", p.display()))
}

struct Case {
    _dir: tempfile::TempDir,
    host: Host,
    web: lw_config::Web,
}

fn case() -> Case {
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let host = Host {
        path: dir.path().join("web-credentials.toml"),
        read: credentials::read,
        write: credentials::write_atomic,
        group: no_group,
        answer: linkwatch,
        addresses: two_ifaces,
        hostname: box_name,
        now,
        utf8: true,
    };
    Case { _dir: dir, host, web: lw_config::Web::default() }
}

fn write_old(c: &Case) {
    credentials::write_atomic(&c.host.path, &credentials::render(&Secret::new(OLD.into()), CREATED), None).unwrap();
}

fn opts(new: bool, yes: bool) -> Opts {
    Opts { new, yes, qr: false, quiet: false }
}

/// Runs the command; gives (exit ok, stdout, stderr).
fn go(c: &Case, o: &Opts, input: &str) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run(&c.web, o, &c.host, &mut Io { out: &mut out, err: &mut err, input: &mut input.as_bytes() });
    (ok, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn file_token(c: &Case) -> Option<String> {
    match credentials::read(&c.host.path) {
        FileToken::Good(s) => Some(s.expose().to_string()),
        _ => None,
    }
}

/// Any 26-character run of the token alphabet: a generated secret.
fn has_secret_like(text: &str) -> bool {
    text.split(|ch: char| !matches!(ch, 'a'..='z' | '2'..='7')).any(|w| w.len() >= 26)
}

#[test]
fn with_a_config_token_show_names_the_config_and_new_changes_nothing() {
    let mut c = case();
    c.web.token = Some(CONFIG_TOKEN.into());
    write_old(&c);
    let before = std::fs::read(&c.host.path).unwrap();
    let (ok, out, _) = go(&c, &opts(false, false), "");
    assert!(ok);
    assert!(out.contains(&format!("Token: {CONFIG_TOKEN}")), "{out}");
    assert!(out.contains("this token comes from the config file; `--new` does not change it"), "{out}");
    let (ok, out, err) = go(&c, &opts(true, true), "");
    assert!(!ok, "--new exits 1");
    assert!(err.contains("this token comes from the config file; `--new` does not change it"), "{err}");
    assert!(!out.contains(CONFIG_TOKEN) && !err.contains(CONFIG_TOKEN), "--new never prints the config token");
    assert_eq!(std::fs::read(&c.host.path).unwrap(), before, "the file is unchanged");
}

#[cfg(unix)]
#[test]
fn new_writes_a_v1_file_with_mode_0640_and_prints_the_new_token() {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let c = case();
    write_old(&c);
    let ino = std::fs::metadata(&c.host.path).unwrap().ino();
    let (ok, out, err) = go(&c, &opts(true, false), "");
    assert!(ok, "{err}");
    let new = file_token(&c).expect("a parseable v1 file");
    assert_ne!(new, OLD);
    let meta = std::fs::metadata(&c.host.path).unwrap();
    assert_eq!(meta.permissions().mode() & 0o777, 0o640);
    assert_ne!(meta.ino(), ino, "replaced by one rename");
    assert!(out.contains(&format!("Token: {new}")), "{out}");
    assert!(out.contains("http://192.0.2.10:8080/") && out.contains("http://192.0.2.11:8080/"), "{out}");
    assert!(out.contains(&format!("http://192.0.2.10:8080/?token={new}")), "{out}");
    assert!(out.contains("http://monitor.local:8080/"), "{out}");
    assert!(out.contains("must sign in again"), "{out}");
    assert!(!out.contains(OLD), "{out}");
}

#[test]
fn without_permission_the_command_says_sudo_and_prints_no_secret() {
    let mut c = case();
    write_old(&c);
    let before = std::fs::read(&c.host.path).unwrap();
    c.host.write = denied;
    let (ok, out, err) = go(&c, &opts(true, true), "");
    assert!(!ok);
    assert!(err.contains("run with sudo"), "{err}");
    assert!(!has_secret_like(&out) && !has_secret_like(&err), "{out}{err}");
    assert!(!out.contains("Token:"), "{out}");
    assert_eq!(std::fs::read(&c.host.path).unwrap(), before);
    // Show: the file cannot be read.
    c.host.read = no_access;
    for new in [false, true] {
        let (ok, out, err) = go(&c, &opts(new, true), "");
        assert!(!ok);
        assert!(err.contains("run with sudo"), "{err}");
        assert!(!out.contains(OLD) && !err.contains(OLD) && !has_secret_like(&out));
    }
    // Root without the linkwatch group: nothing is written.
    let mut c = case();
    write_old(&c);
    c.host.group = group_missing;
    let (ok, _, err) = go(&c, &opts(true, true), "");
    assert!(!ok);
    assert!(err.contains("linkwatch"), "{err}");
    assert_eq!(std::fs::read(&c.host.path).unwrap(), before);
}

#[test]
fn when_the_ui_does_not_answer_the_command_says_port_busy_and_shows_no_address() {
    for answer in [other as fn(SocketAddr) -> UiAnswer, nothing] {
        let mut c = case();
        write_old(&c);
        c.host.answer = answer;
        let (ok, out, _) = go(&c, &opts(false, false), "");
        assert!(ok);
        assert!(out.contains(&format!("Token: {OLD}")), "{out}");
        assert!(out.contains("port busy, change [web] listen"), "{out}");
        assert!(!out.contains("http://"), "no address: {out}");
    }
}

#[test]
fn a_file_this_version_cannot_read_is_replaced_only_after_yes() {
    let mut c = case();
    c.host.answer = loopback_only;
    write_old(&c);
    let later = std::fs::read_to_string(&c.host.path).unwrap().replace("version = 1", "version = 2");
    std::fs::write(&c.host.path, &later).unwrap();
    let (ok, out, _) = go(&c, &opts(true, false), "no\n");
    assert!(!ok);
    assert!(out.contains("cannot read"), "{out}");
    assert_eq!(std::fs::read_to_string(&c.host.path).unwrap(), later, "unchanged without yes");
    let (ok, _, _) = go(&c, &opts(true, false), "");
    assert!(!ok, "no answer (no terminal) is no");
    let (ok, _, _) = go(&c, &opts(true, false), "yes\n");
    assert!(ok);
    assert!(file_token(&c).is_some());
    std::fs::write(&c.host.path, &later).unwrap();
    let (ok, out, _) = go(&c, &opts(true, true), "");
    assert!(ok, "--yes needs no answer");
    let new = file_token(&c).expect("a new file");
    // Review r3 f1: no `listen` line, so the service started with the bad file listens on
    // 127.0.0.1; the new file moves the UI to the home network only after a restart.
    assert!(out.contains("home network (0.0.0.0:8080)"), "the question names the move: {out}");
    let restart = out.find("sudo systemctl restart linkwatch").unwrap_or_else(|| panic!("no restart line: {out}"));
    let addrs = out.find("http://192.0.2.10:8080/").unwrap_or_else(|| panic!("no address: {out}"));
    assert!(restart < addrs, "the restart line comes before the addresses: {out}");
    assert!(out.contains("After the restart, open one of these addresses"), "{out}");
    assert!(!out.contains("\nOpen one of these addresses"), "never as if they answer now: {out}");
    assert!(out.contains(&format!("Token: {new}")), "{out}");
    // An explicit listen: the old and the new listen are equal, so no restart line.
    let mut c = case();
    c.web.listen = Some("0.0.0.0:8080".parse().unwrap());
    write_old(&c);
    std::fs::write(&c.host.path, &later).unwrap();
    let (ok, out, _) = go(&c, &opts(true, true), "");
    assert!(ok);
    assert!(!out.contains("restart linkwatch") && !out.contains("home network ("), "{out}");
    assert!(out.contains("Open one of these addresses"), "{out}");
}

#[test]
fn the_first_token_file_says_the_ui_moves_to_the_home_network() {
    let c = case();
    let (ok, out, err) = go(&c, &opts(false, false), "");
    assert!(!ok, "no token yet");
    assert!(err.contains("sudo linkwatch web token --new"), "{err}");
    let (ok, out2, _) = go(&c, &opts(true, false), "no\n");
    assert!(!ok && file_token(&c).is_none(), "{out}{out2}");
    assert!(out2.contains("0.0.0.0:8080"), "{out2}");
    // --yes --quiet (the postinst): the file, and nothing on the output.
    let (ok, out, err) = go(&c, &Opts { new: true, yes: true, qr: false, quiet: true }, "");
    assert!(ok, "{err}");
    assert!(file_token(&c).is_some());
    assert_eq!((out.as_str(), err.as_str()), ("", ""));
    // With an explicit listen the file moves nothing: no question.
    let mut c = case();
    c.web.listen = Some("127.0.0.1:8080".parse().unwrap());
    let (ok, out, _) = go(&c, &opts(true, false), "");
    assert!(ok);
    assert!(out.contains("this computer only"), "{out}");
}

#[test]
fn the_qr_holds_the_sign_in_address_with_the_token() {
    let mut c = case();
    write_old(&c);
    let want = qrcodegen::QrCode::encode_text(&format!("http://192.0.2.10:8080/?token={OLD}"), qrcodegen::QrCodeEcc::Low).unwrap();
    for utf8 in [true, false] {
        c.host.utf8 = utf8;
        let (ok, out, _) = go(&c, &Opts { new: false, yes: false, qr: true, quiet: false }, "");
        assert!(ok);
        let got = qr::parse(&out, utf8).unwrap_or_else(|| panic!("no QR in: {out}"));
        let size = want.size();
        let modules: Vec<Vec<bool>> = (0..size).map(|y| (0..size).map(|x| want.get_module(x, y)).collect()).collect();
        assert_eq!(got, modules, "utf8 {utf8}");
        if !utf8 {
            assert!(out.is_ascii(), "no UTF-8: ASCII only");
        }
    }
}

/// The restart line comes before the addresses, and no address is named as open now.
fn assert_after_restart(out: &str, case: &str) {
    let restart = out.find("sudo systemctl restart linkwatch").unwrap_or_else(|| panic!("{case}: no restart line: {out}"));
    let addrs = out.find("http://192.0.2.10:8080/").unwrap_or_else(|| panic!("{case}: no address: {out}"));
    assert!(restart < addrs, "{case}: the restart line comes before the addresses: {out}");
    assert!(out.contains("After the restart, open one of these addresses"), "{case}: {out}");
    assert!(!out.contains("\nOpen one of these addresses"), "{case}: never as if they answer now: {out}");
}

// Review 0444 r1 f1: the running service decides, not the token file.
#[test]
fn before_the_restart_a_later_command_shows_no_lan_address_as_open_now() {
    let mut c = case();
    c.host.answer = loopback_only;
    let (ok, out, err) = go(&c, &opts(true, true), "");
    assert!(ok, "{err}");
    assert_after_restart(&out, "first --new");
    for (case, new) in [("second --new", true), ("show", false)] {
        let (ok, out, err) = go(&c, &opts(new, true), "");
        assert!(ok, "{err}");
        assert_after_restart(&out, case);
    }
    // The service listens on the home network already: a new file needs no restart, also when the
    // old file was not valid.
    c.host.answer = linkwatch;
    std::fs::write(&c.host.path, "version = 2\n").unwrap();
    let (ok, out, err) = go(&c, &opts(true, true), "");
    assert!(ok, "{err}");
    assert!(!out.contains("restart linkwatch") && !out.contains("After the restart"), "{out}");
    assert!(out.contains("\nOpen one of these addresses"), "{out}");
    // No service at all: no address.
    c.host.answer = nothing;
    let (ok, out, err) = go(&c, &opts(true, true), "");
    assert!(ok, "{err}");
    assert!(!out.contains("http://") && out.contains("systemctl start linkwatch"), "{out}");
    // No answer in time: "unknown", no address.
    c.host.answer = too_slow;
    let (ok, out, err) = go(&c, &opts(false, false), "");
    assert!(ok, "{err}");
    assert!(!out.contains("http://") && out.contains("Unknown if the UI is open"), "{out}");
}

// Review 0445 r1 f1: a wrong owner or mode needs `chown` or `chmod`, not a new token.
#[cfg(unix)]
#[test]
fn a_wrong_owner_or_mode_gets_the_readers_fix_and_no_advice_for_a_new_token() {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    // (case, mode, root or the test owns it, cause, fix)
    let rows = [
        ("owner", 0o640, false, "is owned by user id", "sudo chown root:linkwatch"),
        ("mode", 0o644, true, "has mode 0644", "sudo chmod 0640"),
    ];
    for (name, mode, trusted, cause, fix) in rows {
        let mut c = case();
        // A directory that the owner rule does not trust: its files have a wrong owner.
        let other = tempfile::tempdir().unwrap();
        if !trusted {
            c.host.path = other.path().join("web-credentials.toml");
        }
        write_old(&c);
        std::fs::set_permissions(&c.host.path, std::fs::Permissions::from_mode(mode)).unwrap();
        // CI may run as root: then give the file to another user.
        if !trusted && std::fs::metadata(&c.host.path).unwrap().uid() == 0 {
            std::os::unix::fs::chown(&c.host.path, Some(65534), None).unwrap();
        }
        let fix = format!("{fix} {}", c.host.path.display());
        let (ok, out, err) = go(&c, &opts(false, false), "");
        assert!(!ok, "{name}");
        assert!(err.contains(cause) && err.contains(&fix), "{name}: {err}");
        assert!(!out.contains("--new") && !err.contains("--new"), "{name}: show advises no new token: {out}{err}");
        assert!(!out.contains(OLD) && !err.contains(OLD), "{name}");
        let (ok, out, err) = go(&c, &opts(true, false), "no\n");
        assert!(!ok, "{name}");
        assert!(out.contains(cause) && out.contains(&fix), "{name}: the question names the cause: {out}");
        assert!(!out.contains("cannot read"), "{name}: {out}");
        assert!(!out.contains(OLD) && !err.contains(OLD), "{name}");
    }
}
