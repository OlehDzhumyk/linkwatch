//! `linkwatch web token` (task 0440, docs/design/web-token.md §5, §8; state table in
//! `tasks/0440-*.md`, round 2b). File I/O in a temporary directory, no netlink: the host facts are
//! fakes.

use super::*;
use lw_check::web_access::UiAnswer;
use lw_config::credentials::{self, FileToken, Secret};
use std::net::Ipv4Addr;

// Tests that need the test switch of the owner rule: only with debug assertions (task 0512).
#[cfg(debug_assertions)]
mod owner_switch;

const OLD: &str = "oldoldoldoldoldoldoldoldol";
const CONFIG_TOKEN: &str = "config-token-0123456789";
const CREATED: &str = "2026-12-08T10:00:00Z";

fn linkwatch(_: SocketAddr) -> UiAnswer {
    UiAnswer::Linkwatch
}
fn two_ifaces(_: &[String]) -> UpAddresses {
    let found = vec![("eth0".into(), Ipv4Addr::new(192, 0, 2, 10)), ("wlan0".into(), Ipv4Addr::new(192, 0, 2, 11))];
    UpAddresses { found, all_read: true }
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
        named: Vec::new(),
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

/// The addresses of a host whose only address on the home network is on the bridge `br0`: `eth0`
/// is a port of it. The sysfs is a fake, and the rule is the real one.
#[cfg(target_os = "linux")]
fn bridge_host(named: &[String]) -> UpAddresses {
    let root = tempfile::tempdir().unwrap();
    for name in ["br0", "docker0", "eth0/device", "eth1/device", "wg0"] {
        std::fs::create_dir_all(root.path().join(name)).unwrap();
    }
    web_access::up_ipv4_in(root.path(), named, |name| {
        let last = match name {
            "br0" => Some(20),
            "docker0" => Some(21),
            "wg0" => Some(22),
            // A cable that is out: the address stays, and nobody can open it.
            "eth1" => Some(23),
            _ => None,
        };
        let ipv4 = last.map(|n| Ipv4Addr::new(192, 0, 2, n));
        Some(lw_model::LinkState { present: true, up: name != "eth1", ipv4, ..Default::default() })
    })
}

/// Task 0523: a bridge with an address and no physical interface with one gives one URL and the
/// QR. `[[interfaces]]` adds the VPN that it names, after nothing else moved.
#[cfg(target_os = "linux")]
#[test]
fn a_host_with_its_address_on_a_bridge_gets_the_url_and_the_qr() {
    let mut c = case();
    c.web.token = Some(CONFIG_TOKEN.into());
    c.web.listen = Some("0.0.0.0:8080".parse().unwrap());
    c.host.addresses = bridge_host;
    let shown = |c: &Case| {
        let (ok, out, err) = go(c, &Opts { qr: true, ..opts(false, false) }, "");
        assert!(ok, "{err}");
        assert!(out.contains(&format!("http://192.0.2.20:8080/?token={CONFIG_TOKEN}")) && out.contains("scan this code"), "{out}");
        out.lines().filter(|l| l.starts_with("  http://192.")).map(|l| l.trim().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(shown(&c), ["http://192.0.2.20:8080/  (br0)"]);
    c.host.named = vec!["br0".into(), "wg0".into()];
    assert_eq!(shown(&c), ["http://192.0.2.20:8080/  (br0)", "http://192.0.2.22:8080/  (wg0)"]);
}

/// Review 0523 r1 f2: the host can have an address that the list leaves out (a VPN, a container).
#[test]
fn a_host_without_a_home_address_is_told_what_the_list_leaves_out() {
    let mut c = case();
    c.web.token = Some(CONFIG_TOKEN.into());
    c.web.listen = Some("0.0.0.0:8080".parse().unwrap());
    c.host.addresses = |_| UpAddresses { found: Vec::new(), all_read: true };
    let (_, out, _) = go(&c, &opts(false, false), "");
    assert!(out.contains("No home network IPv4 address found") && out.contains("VPN and container interfaces are not listed"), "{out}");
}

/// Task 0627: interfaces that were not read are not "no address", and an address that is known (a
/// configured interface) still shows.
#[test]
fn a_host_whose_interfaces_are_not_read_is_not_told_that_it_has_no_address() {
    let mut c = case();
    c.web.token = Some(CONFIG_TOKEN.into());
    c.web.listen = Some("0.0.0.0:8080".parse().unwrap());
    c.host.addresses = |_| UpAddresses { found: Vec::new(), all_read: false };
    let (_, out, _) = go(&c, &opts(false, false), "");
    assert!(out.contains("cannot be read") && !out.contains("No home network IPv4 address found"), "{out}");
    c.host.addresses = |named| UpAddresses { all_read: false, ..two_ifaces(named) };
    let (_, out, _) = go(&c, &opts(false, false), "");
    assert!(out.contains("cannot be read") && out.contains("http://192.0.2.10:8080/  (eth0)"), "{out}");
}
