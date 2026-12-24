//! The check that the running service makes at its start (task 0419, docs/design/first-run.md
//! §2.1): the items of `check`, without what would disturb the run or does not apply to it.

use crate::{Item, Line, check, web_token};
use lw_config::{Config, credentials};
use std::path::Path;

tokio::task_local! {
    /// Set while `check` runs inside the service that measures.
    static IN_SERVICE: ();
}

/// True inside [`check_at_start`]. A check item then must not disturb the measurement.
pub(crate) fn in_service() -> bool {
    IN_SERVICE.try_with(|()| ()).is_ok()
}

/// The items of [`check`] for a service that measures:
/// - no "web port": that item binds the web port for a moment, which at service start races
///   with the bind of the web server and can leave the UI down for the run;
/// - no Wi-Fi scan: the run does not know of it and could blame the Wi-Fi for lost answers;
/// - no "target network" line about the next start: the run has its session already.
pub async fn check_at_start(cfg: &Config) -> Vec<Item> {
    // With the web off, `check` has no web line and never touches the port. The token line, which
    // that also drops, is added back for the real config.
    let mut web_off = cfg.clone();
    web_off.web.enabled = false;
    // Without the web there is no line of home mode, so nothing asks for the fingerprint.
    let mut items = IN_SERVICE.scope((), check(&web_off, |_| String::new())).await;
    let path = Path::new(credentials::CREDENTIALS_PATH);
    put_token_line(&mut items, web_token::token_file(cfg, &credentials::read(path), path).map(Line::into_item));
    items
}

/// A failed path that can come up by itself soon after a service start: no live path, or a `FAIL`
/// line of one interface.
pub fn path_may_come_up(items: &[Item]) -> bool {
    items.iter().any(|i| i.level == crate::Level::Fail && (i.code == "no_live_path" || i.name.starts_with("iface ")))
}

/// Puts the token line where `check` has it: after "clock" and "wired path". A list without a
/// "clock" line is not one of `check`: it stays as it is.
fn put_token_line(items: &mut Vec<Item>, line: Option<Item>) {
    let Some(line) = line else { return };
    let Some(clock) = items.iter().position(|i| i.name == "clock") else { return };
    let wired = items.get(clock + 1).is_some_and(|i| i.name == "wired path");
    items.insert(clock + 1 + usize::from(wired), line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level;
    use crate::preflight_wifi::{FAKE_RADIO, FakeRadio};
    use lw_config::IfaceConfig;
    use lw_model::IfaceRole;
    use std::net::TcpListener;
    use std::path::PathBuf;

    /// A data folder that is removed at the end of the test.
    struct DataDir(PathBuf);

    impl Drop for DataDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn loopback(name: &str) -> (Config, DataDir) {
        let dir = std::env::temp_dir().join(format!("lw-{name}-{}", std::process::id()));
        let mut cfg = Config {
            data_dir: dir.clone(),
            interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
            ..Default::default()
        };
        cfg.router.enabled = false;
        (cfg, DataDir(dir))
    }

    fn names(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).filter(|n| *n != "web port").collect()
    }

    /// The token line of a bad file is in the list, at the place `check` has it, without the secret.
    // It uses the test switch of the owner rule: only with debug assertions (task 0512).
    #[cfg(debug_assertions)]
    #[test]
    fn a_bad_token_file_keeps_its_line_and_fix_and_shows_no_secret() {
        const SECRET: &str = "abcdefghijklmnopqrstuvwxyz";
        let (cfg, dir) = loopback("start-token");
        std::fs::create_dir_all(&dir.0).unwrap();
        credentials::trust_test_dir(&dir.0);
        let path = dir.0.join("web-credentials.toml");
        let bad = format!("version = 1\n[[credential]]\nname = \"owner\"\nkind = \"{SECRET}\"\nsecret = \"{SECRET}\"\ncreated = \"x\"\n");
        credentials::write_atomic(&path, &bad, None).unwrap();
        let line = || web_token::token_file(&cfg, &credentials::read(&path), &path).map(Line::into_item);
        let named = |n: &str| crate::plain(Level::Ok, n, "", None).into_item();
        // (the lines of `check` with the web off) -> the lines of the start check
        let rows: [(&[&str], &[&str]); 3] = [
            (&["clock", "gateway ports"], &["clock", "web token", "gateway ports"]),
            (&["clock", "wired path"], &["clock", "wired path", "web token"]),
            (&["interfaces"], &["interfaces"]),
        ];
        for (before, after) in rows {
            let mut items: Vec<Item> = before.iter().map(|n| named(n)).collect();
            put_token_line(&mut items, line());
            assert_eq!(names(&items), after);
        }
        let got = line().unwrap();
        assert_eq!(got.level, Level::Fail);
        let text = format!("{} {} {:?}", got.name, got.detail, got.fix);
        assert!(got.fix.is_some() && !text.contains(SECRET), "{text}");
    }

    /// Spec §6 row 10.
    #[tokio::test]
    async fn the_start_check_never_touches_the_web_port() {
        let (mut cfg, _dir) = loopback("start-port");

        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        taken.set_nonblocking(true).unwrap();
        cfg.web.listen = Some(taken.local_addr().unwrap());
        let items = check_at_start(&cfg).await;
        assert!(items.iter().all(|i| i.name != "web port"), "a taken port: {:?}", names(&items));
        // `check` asks a port that it cannot bind who holds it: the start check must not even try.
        let asked = taken.accept().map(|_| ()).map_err(|e| e.kind());
        assert_eq!(asked, Err(std::io::ErrorKind::WouldBlock), "the start check connected to the web port");

        // Held but not listening: no other test gets this port, and a web server can still take it.
        let held = tokio::net::TcpSocket::new_v4().unwrap();
        held.set_reuseaddr(true).unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let free = held.local_addr().unwrap();
        cfg.web.listen = Some(free);
        let items = check_at_start(&cfg).await;
        assert!(items.iter().all(|i| i.name != "web port"), "a free port: {:?}", names(&items));
        TcpListener::bind(free).expect("the port stays free for the web server");
        // Every other line of `check` is there, in the same order. A running service has its
        // session, so the one line about the next start is not among them.
        let by_hand = check(&cfg, |_| String::new()).await;
        let next_start = |i: &Item| i.name == "target network" && !i.detail.starts_with("lo: ");
        assert_eq!(by_hand.iter().filter(|i| next_start(i)).count(), 1);
        let kept: Vec<Item> = by_hand.into_iter().filter(|i| !next_start(i)).collect();
        assert_eq!(names(&items), names(&kept));
    }

    /// A scan takes the radio off its channel. The run does not know of a scan of the start
    /// check and could blame the Wi-Fi for the lost answers.
    #[tokio::test]
    async fn only_check_triggers_a_wifi_scan() {
        let (mut cfg, _dir) = loopback("start-scan");
        cfg.interfaces[0].role = Some(IfaceRole::Wifi);
        let radio = FakeRadio::default();
        let items = FAKE_RADIO.scope(radio.clone(), check_at_start(&cfg)).await;
        assert_eq!(radio.scans(), 0, "the start check triggered a scan");
        let line = items.iter().find(|i| i.name == "wifi scan lo").expect("one line says where the scan runs");
        assert_eq!(line.level, Level::Info);
        assert!(line.detail.contains("`linkwatch check`"), "{}", line.detail);

        FAKE_RADIO.scope(radio.clone(), check(&cfg, |_| String::new())).await;
        assert_eq!(radio.scans(), 1, "`check` tries a scan as before");
    }
}
