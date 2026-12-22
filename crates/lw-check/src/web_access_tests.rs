//! Who answers on the web port, and the host facts of `web token` (task 0440; state table in
//! `tasks/0440-*.md`, round 2b).

use super::*;
use crate::Level;
use lw_config::Config;
use std::io::BufRead as _;
use std::net::TcpListener;

/// The style that the linkwatch UI serves (the marker is its first line).
const SIGNIN_CSS: &str = include_str!("../../lw-web/src/signin.css");

/// A server on a free loopback port that gives `answer` to one request, in a thread.
fn serve_once(answer: String) -> (SocketAddr, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut r = std::io::BufReader::new(s.try_clone().unwrap());
        let mut line = String::new();
        while r.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
            line.clear();
        }
        let _ = s.write_all(answer.as_bytes());
    });
    (addr, t)
}

fn linkwatch_answer() -> String {
    format!("HTTP/1.1 200 OK\r\ncontent-type: text/css; charset=utf-8\r\n\r\n{SIGNIN_CSS}")
}

#[test]
fn the_sign_in_style_starts_with_the_marker() {
    assert!(SIGNIN_CSS.starts_with(SIGNIN_STYLE_MARKER), "lw-web signin.css changed its first line");
}

#[test]
fn the_answer_tells_linkwatch_from_another_program() {
    let rows = [
        ("linkwatch", linkwatch_answer(), UiAnswer::Linkwatch),
        ("another web server", "HTTP/1.1 404 Not Found\r\n\r\nnot found".to_string(), UiAnswer::Other),
        ("the marker with an error status", format!("HTTP/1.1 500 Oops\r\n\r\n{SIGNIN_CSS}"), UiAnswer::Other),
        ("not HTTP", "SSH-2.0-OpenSSH_9.6\r\n".to_string(), UiAnswer::Other),
    ];
    for (case, answer, want) in rows {
        let (addr, t) = serve_once(answer);
        assert_eq!(ui_answers(addr), want, "{case}");
        t.join().unwrap();
    }
    // `0.0.0.0` is asked on the loopback address.
    let (addr, t) = serve_once(linkwatch_answer());
    let any = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), addr.port());
    assert_eq!(ui_answers(any), UiAnswer::Linkwatch);
    t.join().unwrap();
    // Nothing listens: a closed port.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert_eq!(ui_answers(closed), UiAnswer::Nothing);
}

#[test]
fn a_port_that_accepts_and_says_nothing_is_unknown() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    // Reads until the probe gives up and closes; never answers.
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let _ = std::io::Read::read_to_end(&mut s, &mut Vec::new());
    });
    assert_eq!(ui_answers(addr), UiAnswer::Unknown);
    t.join().unwrap();
}

/// Review 0575 r1: the deadline is for the whole answer. A server that sends one byte each 0.2 s
/// never lets one read time out; the probe must leave long before its 60 bytes (12 s).
#[test]
fn a_port_that_answers_byte_by_byte_does_not_hold_the_probe() {
    const BYTES: usize = 60;
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let _ = s.read(&mut [0u8; 1024]).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        for sent in 0..BYTES {
            // The read waits 0.2 s, or ends at once when the probe closed the connection.
            let open = s.write_all(b"x").is_ok() && s.read(&mut [0u8; 1]).is_err_and(|e| timed_out(&e));
            if !open {
                return sent;
            }
        }
        BYTES
    });
    assert_eq!(ui_answers(addr), UiAnswer::Unknown);
    let sent = t.join().unwrap();
    assert!(sent < BYTES, "the probe read all {sent} bytes");
}

#[test]
fn a_listen_address_is_open_only_when_it_answers_itself() {
    fn loopback_only(a: SocketAddr) -> UiAnswer {
        if probe_addr(a).ip().is_loopback() { UiAnswer::Linkwatch } else { UiAnswer::Nothing }
    }
    fn lan_slow(a: SocketAddr) -> UiAnswer {
        if probe_addr(a).ip().is_loopback() { UiAnswer::Linkwatch } else { UiAnswer::Unknown }
    }
    let any: SocketAddr = "0.0.0.0:8080".parse().unwrap();
    let lan = Some(Ipv4Addr::new(192, 0, 2, 10));
    let asked: SocketAddr = "192.0.2.10:8080".parse().unwrap();
    // The service still listens on loopback.
    assert_eq!(reach(any, lan, loopback_only), (Reach::AfterRestart, asked));
    // No answer in time on the home network: loopback does not make it open.
    assert_eq!(reach(any, lan, lan_slow), (Reach::Unknown, asked));
    // No interface address: loopback is all that can be asked.
    assert_eq!(reach(any, None, loopback_only), (Reach::Open, any));
}

#[test]
fn check_warns_about_a_busy_web_port_only_when_another_program_holds_it() {
    let cfg = Config::default();
    // The running linkwatch holds the port: no warning.
    let (addr, t) = serve_once(linkwatch_answer());
    let it = crate::preflight_local::web_port(&cfg, addr).unwrap();
    assert_eq!(it.level, Level::Ok, "{}", it.detail);
    assert!(it.detail.contains("running linkwatch"), "{}", it.detail);
    t.join().unwrap();
    // Another program: the warning with the fix.
    let (addr, t) = serve_once("HTTP/1.1 404 Not Found\r\n\r\n".into());
    let it = crate::preflight_local::web_port(&cfg, addr).unwrap();
    assert_eq!(it.level, Level::Warn, "{}", it.detail);
    assert!(it.fix.as_deref().unwrap_or("").contains("change [web] listen"));
    t.join().unwrap();
    // A free port.
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert_eq!(crate::preflight_local::web_port(&cfg, free).unwrap().level, Level::Ok);
}

#[test]
fn host_facts_are_read_from_their_files() {
    let group = "root:x:0:\nadm:x:4:syslog\nlinkwatch:x:998:\n";
    assert_eq!(group_id_in(group, "linkwatch"), Some(998));
    assert_eq!(group_id_in(group, "link"), None, "a prefix is not the group");
    assert_eq!(group_id_in("", "linkwatch"), None);
    let status = "Name:\tlinkwatch\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n";
    assert_eq!(effective_uid(status), Some(0), "the second field is the effective user");
    assert_eq!(effective_uid("Uid:\t0\t1000\t1000\t1000\n"), Some(1000));
}
