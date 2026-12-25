//! `linkwatch web approve` (task 0443 step 2, docs/design/web-pairing.md §6, §12 row 16): the
//! service and the token file are fakes (`test_util`), the socket tables are of the kernel (task 0575).

use super::test_util::{TOKEN, answer, good, host, linkwatch_style, port_without_listener, read_request, serve, service, web};
use super::*;
use std::net::TcpListener;

fn missing(_: &Path) -> FileToken {
    FileToken::Missing
}
fn bad(_: &Path) -> FileToken {
    FileToken::Bad("unknown key".into())
}

fn go(web: &lw_config::Web, code: Option<&str>, host: &Host) -> (bool, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run(web, code, host, &mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(!out.contains(TOKEN) && !err.contains(TOKEN), "the token is printed: {out} {err}");
    (ok, out, err)
}

/// The service can have stopped its tries: the text says how to see that, and promises nothing.
const TRIES: &str = "the service tries the port again, at most 60 s apart, unless its journal line \"web UI not available\" says that it \
                     does not try again";

const APPROVED: &str =
    r#"{"code":"k7mq-2xfp","ip":"192.0.2.30","user_agent":"Firefox on Android","kind":"full","name":"firefox-android-k7mq"}"#;

#[test]
fn an_approval_sends_the_bearer_token_and_json_and_says_who_got_in() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let (ok, out, err) = go(&web(addr), Some("K7MQ 2XFP"), &host(good));
    assert!(ok, "{err}");
    assert!(out.contains("Approved k7mq-2xfp (Firefox on Android, 192.0.2.30): full access as firefox-android-k7mq"), "{out}");
    assert!(out.contains("web revoke firefox-android-k7mq"), "{out}");
    let req = req.join().unwrap();
    assert!(req.starts_with("POST /api/pair/approve HTTP/1.0\r\n"), "{req}");
    assert!(req.contains(&format!("Authorization: Bearer {TOKEN}\r\n")), "{req}");
    assert!(req.contains("Content-Type: application/json\r\n"), "{req}");
    assert!(req.ends_with(r#"{"code":"k7mq-2xfp","kind":"full"}"#), "{req}");
    assert!(!req.to_ascii_lowercase().contains("origin:"), "{req}");
}

/// Task 0568: the first 4 characters go to the service as they are; the text names the whole code.
#[test]
fn four_characters_are_enough() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let (ok, out, err) = go(&web(addr), Some(" K7-MQ"), &host(good));
    assert!(ok && out.contains("Approved k7mq-2xfp ("), "{out} {err}");
    assert!(req.join().unwrap().ends_with(r#"{"code":"k7mq","kind":"full"}"#));
}

#[test]
fn the_config_token_is_used_before_the_file() {
    let (addr, req) = service(answer("200 OK", APPROVED));
    let w = lw_config::Web { token: Some("config-token-0123456789".into()), ..web(addr) };
    let (ok, _, err) = go(&w, Some("k7mq-2xfp"), &host(missing));
    assert!(ok, "{err}");
    assert!(req.join().unwrap().contains("Authorization: Bearer config-token-0123456789\r\n"));
}

#[test]
fn unknown_and_used_codes_fail_with_their_reason() {
    let (addr, _req) = service(answer("404 Not Found", r#"{"error":"no waiting sign-in"}"#));
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("No waiting sign-in with code k7mq-2xfp. Codes live 5 minutes"), "{err}");

    let (addr, _req) = service(answer("409 Conflict", r#"{"error":"already approved"}"#));
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("Code k7mq-2xfp is already approved."), "{err}");
}

/// Task 0830: nothing listens. Each command says the same: the causes, each with its step.
#[test]
fn every_command_says_the_same_when_nothing_listens() {
    use crate::cli::web_token::Io;
    use crate::cli::{web_guests, web_home, web_open};
    type Command = fn(&Web, &Host, &mut Vec<u8>, &mut Vec<u8>) -> bool;
    let rows: [(&str, Command); 6] = [
        ("open", |w, h, o, e| web_open::run(w, h, o, e)),
        ("approve", |w, h, o, e| run(w, Some("k7mq-2xfp"), h, o, e)),
        ("devices", |w, h, o, e| web_guests::list(w, web_guests::Show::All, h, o, e)),
        ("guests", |w, h, o, e| web_guests::list(w, web_guests::Show::Guests, h, o, e)),
        ("revoke", |w, h, o, e| web_guests::revoke(w, &web_guests::Revoke::All, h, o, e)),
        ("home", |w, h, o, e| web_home::run(w, &web_home::Action::Show, h, &mut Io { out: o, err: e, input: &mut std::io::empty() })),
    ];
    let (_reserved, addr) = port_without_listener();
    let want = format!("{}\n", not_listening(addr));
    assert!(want.contains("If the service is stopped") && want.contains("possibly could not take the port"), "{want}");
    for (name, command) in rows {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = command(&web(addr), &host(good), &mut out, &mut err);
        assert!(!ok && out.is_empty(), "{name}");
        assert_eq!(String::from_utf8(err).unwrap(), want, "{name}");
    }
}

/// Task 0830: a listener that says nothing for 1 s is no stopped service, and it gets no token.
#[test]
fn a_listener_that_is_slow_is_not_called_stopped() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (ok, _, err) = go(&web(l.local_addr().unwrap()), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("did not answer in 1 s") && err.contains("run the command again"), "{err}");
    assert!(!err.contains("systemctl"), "{err}");
    let (mut s, _) = l.accept().unwrap();
    let question = read_request(&mut s);
    assert!(question.starts_with("GET /signin.css ") && !question.contains(TOKEN), "{question}");
}

/// Task 0849 f6: the kernel holds the port of the service, but its queue is full, so the connect gets no
/// answer. That is slow too, not stopped.
#[tokio::test]
async fn a_connect_that_is_slow_is_not_called_stopped() {
    let (socket, addr) = port_without_listener();
    let _listener = socket.listen(0).unwrap(); // nobody accepts
    let mut queue = Vec::new();
    while let Ok(s) = TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(300)) {
        queue.push(s);
        assert!(queue.len() < 16, "the queue of the listener has no end");
    }
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(err.contains("did not answer in 1 s") && err.contains("Nothing was sent or changed"), "{err}");
}

/// Task 0849 f1: the service took the request with the token and closed the connection with no answer.
#[test]
fn a_service_that_closes_after_the_request_can_have_done_the_change() {
    let (addr, req) = service(String::new());
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    assert!(req.join().unwrap().contains(TOKEN), "the request did not go out");
    assert!(err.contains("closed the connection") && err.contains("can be done already") && err.contains("web devices"), "{err}");
    assert!(!err.contains("port") && !err.contains("busy") && !err.contains("systemctl"), "{err}");
}

/// Task 0849 f1, review 0846 r1 f5: the connection breaks between the last check and the request, so the
/// write fails. A part can be out, so the text is the same as after a request with no answer.
#[test]
fn a_write_that_fails_can_have_done_the_change() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let (break_it, breaks) = std::sync::mpsc::channel::<()>();
    let (broken, is_broken) = std::sync::mpsc::channel::<()>();
    let service = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        // One byte only: a close with bytes that nobody read resets the connection.
        std::io::Read::read_exact(&mut s, &mut [0]).unwrap();
        s.write_all(linkwatch_style().as_bytes()).unwrap();
        breaks.recv().unwrap();
        drop(s);
        broken.send(()).unwrap();
    });
    let asked = std::cell::Cell::new(0);
    let sockets = move || {
        let now = Sockets::read();
        asked.set(asked.get() + 1);
        if asked.get() == 2 {
            break_it.send(()).unwrap(); // the last check has its table: the request is next
            is_broken.recv().unwrap();
        }
        now
    };
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &Host { sockets: Box::new(sockets), ..host(good) });
    service.join().unwrap();
    assert!(!ok);
    assert!(err.contains("closed the connection") && err.contains("can be done already"), "{err}");
}

/// No token, a bad file or a bad code: nothing is sent.
#[test]
fn without_a_token_or_a_code_no_request_is_sent() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let addr = l.local_addr().unwrap();
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(missing));
    assert!(!ok);
    assert!(err.contains("sudo linkwatch web token --new"), "{err}");
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(bad));
    assert!(!ok);
    assert!(err.contains("the token file is not valid"), "{err}");
    for bad in ["", "k7m", "k7mq2", "k7mq-2xf", "k7mq-2xfpp", "k7mu"] {
        let (ok, _, err) = go(&web(addr), Some(bad), &host(good));
        assert!(!ok);
        assert!(err.contains("8 characters") && err.contains("the first 4 are enough"), "{bad}: {err}");
    }
    assert!(l.accept().is_err(), "a request was sent");
}

#[test]
fn without_a_code_the_waiting_browsers_are_listed() {
    let list = r#"[{"code":"k7mq-2xfp","age_s":42,"ip":"192.0.2.30","user_agent":"Firefox\u001b[2J on Android"}]"#;
    let (addr, req) = service(answer("200 OK", list));
    let (ok, out, err) = go(&web(addr), None, &host(good));
    assert!(ok, "{err}");
    assert!(out.contains("k7mq-2xfp") && out.contains("42 s") && out.contains("192.0.2.30"), "{out}");
    assert!(!out.contains('\u{1b}'), "a control character reaches the terminal: {out:?}");
    assert!(req.join().unwrap().starts_with("GET /api/pair HTTP/1.0\r\n"));

    let (addr, _req) = service(answer("200 OK", "[]"));
    let (ok, out, _) = go(&web(addr), None, &host(good));
    assert!(ok);
    assert!(out.contains("No browser waits for approval."), "{out}");
}

/// Review f3: the token goes only to linkwatch. Another program on the port gets the token-free
/// probe and nothing more.
#[test]
fn another_program_on_the_port_is_named_and_gets_no_token() {
    let (addr, h) = serve(vec!["HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_string()]);
    let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
    assert!(!ok);
    // The service tries a free port itself, but it can have stopped that; only the change of the config needs a restart.
    let (stop, change) = err.split_once("Or change [web] listen").expect("two ways");
    assert!(stop.contains("port busy") && stop.contains(TRIES) && !stop.contains("takes the port") && !stop.contains("restart"), "{err}");
    assert!(change.contains("restart the service"), "{err}");
    let (l, reqs) = h.join().unwrap();
    assert!(reqs[0].starts_with("GET /signin.css HTTP/1.0\r\n") && !reqs[0].contains(TOKEN), "{}", reqs[0]);
    assert_eq!(reqs[1], "", "a second request was sent on the connection");
    l.set_nonblocking(true).unwrap();
    assert!(l.accept().is_err(), "a second request (with the token) was sent");
}

/// Step 3: `--view [--name]` sends kind view and the name; the answer names the guest and how to
/// revoke it. A bad name sends nothing.
#[test]
fn a_view_approval_sends_the_kind_and_the_name() {
    let reply = r#"{"code":"k7mq-2xfp","ip":"192.0.2.30","user_agent":"Firefox on Android","kind":"view","name":"phone-2"}"#;
    let (addr, req) = service(answer("200 OK", reply));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = run_as(&web(addr), Some("k7mq-2xfp"), &Kind::View(Some("phone-2")), &host(good), &mut out, &mut err);
    let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
    assert!(ok, "{err}");
    assert!(out.contains("view-only access as phone-2 (revoke: sudo linkwatch web revoke phone-2)"), "{out}");
    assert!(req.join().unwrap().ends_with(r#"{"code":"k7mq-2xfp","kind":"view","name":"phone-2"}"#));

    let (addr, _req) = service(answer("409 Conflict", r#"{"error":"cannot add the guest: at most 20 guests; the list has 21"}"#));
    let mut err = Vec::new();
    assert!(!run_as(&web(addr), Some("k7mq-2xfp"), &Kind::View(None), &host(good), &mut Vec::new(), &mut err));
    let err = String::from_utf8(err).unwrap();
    assert!(err.contains("at most 20 guests") && !err.contains("already approved"), "{err}");

    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let mut err = Vec::new();
    assert!(!run_as(
        &web(l.local_addr().unwrap()),
        Some("k7mq-2xfp"),
        &Kind::View(Some("Phone 2")),
        &host(good),
        &mut Vec::new(),
        &mut err
    ));
    assert!(String::from_utf8(err).unwrap().contains("a name has 1 to 32 characters"));
    assert!(l.accept().is_err(), "a request was sent");
}

/// The row of `text` for the server side of a connection to `port`, with another uid.
fn accepted_by(uid: u32, port: u16, text: &str) -> String {
    let at_port = format!(":{port:04X}");
    let line = |l: &str| {
        let mut f: Vec<String> = l.split_whitespace().map(String::from).collect();
        if f.len() > 9 && f[1].ends_with(&at_port) && f[3] == "01" {
            f[7] = uid.to_string();
        }
        f.join(" ")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// Review 0575 r2: the service took the request and is slow. The change can be done, so the text
/// must not say that the service is stopped.
#[test]
fn a_service_that_does_not_answer_in_time_can_have_done_the_change() {
    for part in ["", "HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n{"] {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            read_request(&mut s);
            s.write_all(linkwatch_style().as_bytes()).unwrap();
            let req = read_request(&mut s);
            s.write_all(part.as_bytes()).unwrap();
            read_request(&mut s); // the connection stays open until the command leaves
            req
        });
        let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &host(good));
        assert!(!ok);
        assert!(h.join().unwrap().starts_with("POST /api/pair/approve "));
        assert!(err.contains("in 1 s") && err.contains("can be done already") && err.contains("web devices"), "{part:?}: {err}");
        assert!(!err.contains("systemctl start"), "{part:?}: {err}");
    }
}

/// The answer of the socket tables for one question.
type Tables = fn(u16) -> Result<Sockets, Refusal>;

/// Task 0575, a real listener of another user: it would answer the marker, and it gets no
/// connection, so no byte of the token.
#[test]
fn a_listener_of_another_user_gets_no_connection() {
    use std::os::unix::fs::{MetadataExt as _, fchown};
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let mut h = host(good);
    if std::fs::metadata("/proc/self").unwrap().uid() == 0 {
        fchown(&l, Some(4242), None).unwrap(); // root (the local Docker run): the socket goes to another user
    } else {
        h.data_dir = PathBuf::from("/etc"); // root is the service user, this test is not
    }
    let port = l.local_addr().unwrap().port();
    let (ok, _, err) = go(&web(l.local_addr().unwrap()), Some("k7mq-2xfp"), &h);
    assert!(!ok);
    assert!(err.contains("the web token was not sent") && err.contains(&format!("holds port {port}")), "{err}");
    assert!(err.contains("sudo ss -ltnp") && err.contains(TRIES) && !err.contains("takes the port") && !err.contains("restart"), "{err}");
    // The process id decides, not the name; no advice to give the directory to the shown user.
    assert!(err.contains("systemctl show -p MainPID,User linkwatch"), "{err}");
    assert!(!err.contains("if it is linkwatch") && !err.contains("wrong owner") && !err.contains("chown"), "{err}");
    assert!(l.accept().is_err(), "a connection was made");
}

/// Task 0575: no table, or no owner of the data directory: no connection, and the text says why.
#[test]
fn an_unknown_holder_of_the_port_gets_no_connection() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let w = web(l.local_addr().unwrap());
    let unreadable = Host { sockets: Box::new(|| Err(Refusal::Unreadable("no table".into()))), ..host(good) };
    let no_dir = Host { data_dir: PathBuf::from("/nonexistent/linkwatch-data"), ..host(good) };
    for (h, want) in [(unreadable, "cannot see which program holds port"), (no_dir, "the owner of the data directory")] {
        let (ok, _, err) = go(&w, None, &h);
        assert!(!ok);
        assert!(err.contains("the web token was not sent") && err.contains(want), "{err}");
        assert!(!err.contains("linkwatch-data"), "the text shows the data directory: {err}");
        assert!(l.accept().is_err(), "{want}: a connection was made");
    }
}

/// Task 0575: the first check is good and the program answers the marker, then the tables change.
/// The connection got the marker question only.
#[test]
fn a_change_after_the_connect_sends_no_token() {
    let real: Tables = |_| Sockets::read();
    let stopped: Tables = |_| Sockets::parse("local_address", "local_address");
    let unreadable: Tables = |_| Err(Refusal::Unreadable("no table".into()));
    let taken: Tables = |port| {
        let text = |name: &str| std::fs::read_to_string(format!("/proc/net/{name}")).unwrap();
        Sockets::parse(&accepted_by(4242, port, &text("tcp")), &text("tcp6"))
    };
    // (case, the tables of the second check, the error; None: the token goes out)
    let rows = [
        ("no change", real, None),
        ("the listener is gone", stopped, Some("does not answer on")),
        ("the table is not readable", unreadable, Some("cannot see which program")),
        ("another user accepted the connection", taken, Some("a program of user id 4242 holds port")),
    ];
    for (case, second, want) in rows {
        let (addr, h) = serve(vec![linkwatch_style(), answer("200 OK", APPROVED)]);
        let asked = std::cell::Cell::new(0);
        let sockets = move || {
            asked.set(asked.get() + 1);
            if asked.get() == 1 { Sockets::read() } else { second(addr.port()) }
        };
        let (ok, _, err) = go(&web(addr), Some("k7mq-2xfp"), &Host { sockets: Box::new(sockets), ..host(good) });
        let (_, reqs) = h.join().unwrap();
        assert!(reqs[0].starts_with("GET /signin.css ") && !reqs[0].contains(TOKEN), "{case}: {}", reqs[0]);
        assert_eq!(ok, want.is_none(), "{case}: {err}");
        match want {
            None => assert!(reqs[1].contains(TOKEN), "{case}: {}", reqs[1]),
            Some(text) => {
                assert_eq!(reqs[1..], ["", ""], "{case}: bytes after the marker question");
                assert!(err.contains(text), "{case}: {err}");
            }
        }
    }
}
