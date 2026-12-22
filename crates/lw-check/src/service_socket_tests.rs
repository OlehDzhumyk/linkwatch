//! Who holds the web port (task 0575; state table in `tasks/0575-*.md`): the parser and the rule
//! with table text, then the same rule on the tables of the running kernel.

use super::*;

const HEAD: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
const SERVICE: ServiceUser = ServiceUser(995);
const OTHER: u32 = 1001;

/// One row in the form of the kernel. The addresses are little-endian words, as on x86 and ARM.
fn row(local: &str, remote: &str, st: &str, uid: u32, inode: u64) -> String {
    format!("   0: {local} {remote} {st} 00000000:00000000 00:00000000 00000000 {uid:5}        0 {inode} 1 0000000000000000 100 0 0 10 0\n")
}

fn listen(local: &str, uid: u32) -> String {
    let nobody = if local.len() > 13 { "00000000000000000000000000000000:0000" } else { "00000000:0000" };
    row(local, nobody, "0A", uid, 4711)
}

fn sockets(tcp: &str, tcp6: &str) -> Sockets {
    Sockets::parse(&format!("{HEAD}{tcp}"), &format!("{HEAD}{tcp6}")).unwrap()
}

const fn foreign(uid: u32) -> Result<(), Refusal> {
    Err(Refusal::Foreign { uid, service: 995 })
}

/// Port 8080 is `1F90`.
#[cfg(target_endian = "little")]
#[test]
fn a_listener_that_can_take_the_connection_must_belong_to_the_service() {
    const LO: &str = "0100007F:1F90"; // 127.0.0.1
    const ANY: &str = "00000000:1F90"; // 0.0.0.0
    const DOC: &str = "0A0200C0:1F90"; // 192.0.2.10
    const ANY6: &str = "00000000000000000000000000000000:1F90"; // [::]
    const LO6: &str = "00000000000000000000000001000000:1F90"; // [::1]
    const LO_MAPPED: &str = "0000000000000000FFFF00000100007F:1F90"; // [::ffff:127.0.0.1]
    const ANY_MAPPED: &str = "0000000000000000FFFF000000000000:1F90"; // [::ffff:0.0.0.0]
    const DOC6: &str = "B80D0120000000000000000001000000:1F90"; // [2001:db8::1]
    let ours = |a: &str| listen(a, 995);
    let theirs = |a: &str| listen(a, OTHER);
    let none = String::new;
    // (case, target, /proc/net/tcp, /proc/net/tcp6, want)
    let rows = [
        ("the exact address", "127.0.0.1:8080", ours(LO), none(), Ok(())),
        ("0.0.0.0", "127.0.0.1:8080", ours(ANY), none(), Ok(())),
        ("[::] takes IPv4", "127.0.0.1:8080", none(), ours(ANY6), Ok(())),
        ("a mapped address", "127.0.0.1:8080", none(), ours(LO_MAPPED), Ok(())),
        ("a LAN address", "192.0.2.10:8080", ours(DOC), none(), Ok(())),
        ("an IPv6 address", "[2001:db8::1]:8080", none(), ours(DOC6), Ok(())),
        ("[::1] on [::]", "[::1]:8080", none(), ours(ANY6), Ok(())),
        ("root", "127.0.0.1:8080", listen(LO, 0), none(), Ok(())),
        ("another user, exact", "127.0.0.1:8080", theirs(LO), none(), foreign(OTHER)),
        ("another user, 0.0.0.0", "127.0.0.1:8080", theirs(ANY), none(), foreign(OTHER)),
        ("another user, [::]", "127.0.0.1:8080", none(), theirs(ANY6), foreign(OTHER)),
        ("another user, mapped", "127.0.0.1:8080", none(), theirs(LO_MAPPED), foreign(OTHER)),
        ("another user, mapped 0.0.0.0", "127.0.0.1:8080", none(), theirs(ANY_MAPPED), foreign(OTHER)),
        ("another user, [::1]", "[::1]:8080", none(), theirs(LO6), foreign(OTHER)),
        ("a user that is not known here", "127.0.0.1:8080", listen(LO, 65534), none(), foreign(65534)),
        ("ours first, then another user", "127.0.0.1:8080", ours(ANY) + &theirs(LO), none(), foreign(OTHER)),
        ("ours on IPv4, another user on [::]", "127.0.0.1:8080", ours(ANY), theirs(ANY6), foreign(OTHER)),
        ("no row", "127.0.0.1:8080", none(), none(), Err(Refusal::NoListener)),
        ("another port", "127.0.0.1:8081", ours(LO) + &theirs(ANY), ours(ANY6), Err(Refusal::NoListener)),
        ("another address", "127.0.0.1:8080", ours(DOC), ours(LO6), Err(Refusal::NoListener)),
        ("0.0.0.0 takes no IPv6", "[::1]:8080", ours(ANY), none(), Err(Refusal::NoListener)),
        ("a row that does not listen", "127.0.0.1:8080", row(LO, LO, "01", 995, 5), none(), Err(Refusal::NoListener)),
        // It can take no connection to this address, so it blocks nothing.
        ("another user on another address", "127.0.0.1:8080", ours(LO) + &theirs(DOC), theirs(LO6), Ok(())),
    ];
    for (case, to, tcp, tcp6, want) in rows {
        assert_eq!(sockets(&tcp, &tcp6).listeners(to.parse().unwrap(), SERVICE), want, "{case}");
    }
}

/// The client is 127.0.0.1:49228 (`C04C`).
#[cfg(target_endian = "little")]
#[test]
fn the_other_end_of_the_connection_must_be_accepted_by_the_service() {
    const TO: &str = "0100007F:1F90";
    const OWN: &str = "0100007F:C04C";
    let own = || row(OWN, TO, "01", 0, 77);
    // (case, rows, want)
    let rows = [
        ("accepted by the service", own() + &row(TO, OWN, "01", 995, 78), Ok(())),
        // The kernel accepted for another user (AF_SMC): no listener of root, so uid 0 proves nothing.
        ("uid 0, the service listens", listen(TO, 995) + &own() + &row(TO, OWN, "01", 0, 78), Err(Refusal::NotAccepted)),
        ("uid 0, nobody listens", own() + &row(TO, OWN, "01", 0, 78), Err(Refusal::NotAccepted)),
        ("uid 0, root listens elsewhere", listen("0A0200C0:1F90", 0) + &row(TO, OWN, "01", 0, 78), Err(Refusal::NotAccepted)),
        ("uid 0, root listens", listen(TO, 0) + &own() + &row(TO, OWN, "01", 0, 78), Ok(())),
        ("uid 0, root listens on 0.0.0.0", listen("00000000:1F90", 0) + &row(TO, OWN, "01", 0, 78), Ok(())),
        ("root listens, the service accepted", listen(TO, 0) + &own() + &row(TO, OWN, "01", 995, 78), Ok(())),
        ("root listens, another user accepted", listen(TO, 0) + &row(TO, OWN, "01", OTHER, 78), foreign(OTHER)),
        ("accepted by another user", own() + &row(TO, OWN, "01", OTHER, 78), foreign(OTHER)),
        ("not accepted, uid 0", own() + &row(TO, OWN, "01", 0, 0), Err(Refusal::NotAccepted)),
        ("not accepted, uid of the service", own() + &row(TO, OWN, "01", 995, 0), Err(Refusal::NotAccepted)),
        ("closed by the other end", own() + &row(TO, OWN, "04", 995, 78), Err(Refusal::NotAccepted)),
        ("only our own end: the port is forwarded", own(), Err(Refusal::NotAccepted)),
        ("another client of the service", own() + &row(TO, "0100007F:C04D", "01", 995, 78), Err(Refusal::NotAccepted)),
        ("the service, then another user", row(TO, OWN, "01", 995, 78) + &row(TO, OWN, "01", OTHER, 79), foreign(OTHER)),
    ];
    let (to, client) = ("127.0.0.1:8080".parse().unwrap(), "127.0.0.1:49228".parse().unwrap());
    for (case, tcp, want) in rows {
        assert_eq!(sockets(&tcp, "").connection(to, client, SERVICE), want, "{case}");
    }
    // A listener on [::] has the IPv4 client in the IPv6 table.
    let mapped = |a: &str| format!("0000000000000000FFFF0000{a}");
    for (uid, want) in [(995, Ok(())), (OTHER, foreign(OTHER))] {
        assert_eq!(sockets(&own(), &row(&mapped(TO), &mapped(OWN), "01", uid, 78)).connection(to, client, SERVICE), want, "{uid}");
    }
}

#[test]
fn a_table_that_is_missing_or_does_not_parse_refuses() {
    let good = listen("0100007F:1F90", 995);
    let ok = format!("{HEAD}{good}");
    assert!(Sockets::parse(&ok, HEAD).is_ok());
    let bad = [
        ("an empty file", String::new()),
        ("no header", good.clone()),
        ("a row that is cut", format!("{ok}   1: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000   9")),
        ("an empty row", format!("{ok}\n")),
        ("a short address", format!("{ok}{}", good.replace("0100007F", "0100007"))),
        ("an address that is no number", format!("{ok}{}", good.replace("0100007F", "0100007G"))),
        ("an address with a sign", format!("{ok}{}", good.replace("0100007F", "+100007F"))),
        ("no port", format!("{ok}{}", good.replace(":1F90", ""))),
        ("a state that is no number", format!("{ok}{}", good.replace(" 0A ", " XX "))),
        ("a uid that is no number", format!("{ok}{}", good.replace("  995 ", "  -1 "))),
        ("an inode that is no number", format!("{ok}{}", good.replace(" 4711 ", " x "))),
    ];
    for (case, text) in bad {
        assert!(matches!(Sockets::parse(&text, HEAD), Err(Refusal::Unreadable(_))), "tcp: {case}");
        assert!(matches!(Sockets::parse(HEAD, &text), Err(Refusal::Unreadable(_))), "tcp6: {case}");
    }
    // One of the two files is missing: the other one is not enough.
    let dir = std::env::temp_dir().join(format!("lw-sockets-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let mut seen = vec![Sockets::read_in(&dir)];
    std::fs::write(dir.join("tcp"), &ok).unwrap();
    seen.push(Sockets::read_in(&dir));
    std::fs::write(dir.join("tcp6"), HEAD).unwrap();
    let both = Sockets::read_in(&dir);
    std::fs::remove_file(dir.join("tcp")).unwrap();
    seen.push(Sockets::read_in(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(both.is_ok(), "{both:?}");
    for (i, got) in seen.into_iter().enumerate() {
        assert!(matches!(got, Err(Refusal::Unreadable(_))), "{i}: {got:?}");
    }
}

#[test]
fn the_service_user_is_the_owner_of_the_data_dir() {
    assert_eq!(ServiceUser::from_uid(Some(995)), Ok(SERVICE));
    for (case, uid) in [("a user that is not known here", Some(65534)), ("no owner", None)] {
        assert!(matches!(ServiceUser::from_uid(uid), Err(Refusal::NoServiceUser(_))), "{case}");
    }
    let missing = std::env::temp_dir().join(format!("lw-no-data-{}", uuid::Uuid::new_v4()));
    let Err(Refusal::NoServiceUser(why)) = ServiceUser::of(&missing) else { panic!("a missing directory has an owner") };
    assert!(!why.contains("lw-no-data"), "the text shows the path: {why}");
    #[cfg(target_os = "linux")]
    assert_eq!(ServiceUser::of(Path::new("/proc/self")), Ok(ServiceUser(nix::unistd::geteuid().as_raw())));
}

/// The tables of the kernel that runs the test: the form of the rows is a fact, not our guess.
#[cfg(target_os = "linux")]
mod kernel {
    use super::super::*;
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::os::unix::fs::fchown;

    fn me() -> ServiceUser {
        ServiceUser(nix::unistd::geteuid().as_raw())
    }

    /// A user that is not the user of this test and not root.
    fn stranger() -> ServiceUser {
        ServiceUser(me().0 + 4242)
    }

    #[test]
    fn the_kernel_tables_show_each_kind_of_listener() {
        for bind in ["127.0.0.1:0", "0.0.0.0:0", "[::]:0", "[::ffff:127.0.0.1]:0"] {
            let l = TcpListener::bind(bind).unwrap();
            let to = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), l.local_addr().unwrap().port());
            assert_eq!(Sockets::read().unwrap().listeners(to, me()), Ok(()), "{bind}");
            // Root (the local Docker run): the socket goes to another user. Else (the CI host): we expect another user.
            let user = if me().0 == ROOT {
                fchown(&l, Some(4242), None).unwrap();
                me()
            } else {
                stranger()
            };
            let got = Sockets::read().unwrap().listeners(to, user);
            assert!(matches!(got, Err(Refusal::Foreign { .. })), "{bind}: {got:?}");
            drop(l);
            assert_eq!(Sockets::read().unwrap().listeners(to, me()), Err(Refusal::NoListener), "{bind}");
        }
    }

    #[test]
    fn a_connection_counts_only_after_the_service_accepted_it() {
        for bind in ["127.0.0.1:0", "[::]:0"] {
            let l = TcpListener::bind(bind).unwrap();
            let to = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), l.local_addr().unwrap().port());
            let c = TcpStream::connect(to).unwrap();
            let own = c.local_addr().unwrap();
            assert_eq!(Sockets::read().unwrap().connection(to, own, me()), Err(Refusal::NotAccepted), "{bind}: not accepted");
            let (s, _) = l.accept().unwrap();
            assert_eq!(Sockets::read().unwrap().connection(to, own, me()), Ok(()), "{bind}: accepted");
            let user = if me().0 == ROOT {
                fchown(&s, Some(4242), None).unwrap();
                me()
            } else {
                stranger()
            };
            let got = Sockets::read().unwrap().connection(to, own, user);
            assert!(matches!(got, Err(Refusal::Foreign { .. })), "{bind}: {got:?}");
            drop(s);
            assert_eq!(Sockets::read().unwrap().connection(to, own, me()), Err(Refusal::NotAccepted), "{bind}: closed");
        }
    }
}
