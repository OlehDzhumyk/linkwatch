//! The check that the running service makes at its start (task 0419, docs/design/first-run.md
//! §2.1): the items of `check` without the web port item.

use crate::{Item, check};
use lw_config::Config;

/// The items of [`check`] without "web port". That item binds the web port for a moment: at
/// service start it races with the bind of the web server and can leave the UI down for the run.
pub async fn check_at_start(cfg: &Config) -> Vec<Item> {
    check(cfg).await
}

#[cfg(test)]
mod tests {
    use super::*;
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

        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        cfg.web.listen = Some(free);
        let items = check_at_start(&cfg).await;
        assert!(items.iter().all(|i| i.name != "web port"), "a free port: {:?}", names(&items));
        TcpListener::bind(free).expect("the port stays free for the web server");
        // Every other line of `check` is there, in the same order.
        assert_eq!(names(&items), names(&check(&cfg).await));
    }
}
