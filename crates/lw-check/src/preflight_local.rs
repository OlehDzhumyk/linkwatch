//! Local checks of `check`: data dir, clock sync, wired path, web port.

use crate::{Item, Level, item};
use lw_config::Config;
use lw_model::IfaceRole;

/// Storage.
pub(crate) fn data_dir(cfg: &Config) -> Item {
    let dd = &cfg.data_dir;
    match std::fs::create_dir_all(dd).and_then(|_| tempfile_probe(dd)) {
        Ok(free) => {
            let lvl = if free < cfg.storage.min_free_bytes { Level::Warn } else { Level::Ok };
            item(
                lvl,
                "data dir",
                format!("{} writable, {:.1} GB free", dd.display(), free as f64 / 1e9),
                (lvl != Level::Ok).then_some("free space or set data_dir elsewhere"),
            )
            .code("disk_low")
        }
        Err(e) => item(
            Level::Fail,
            "data dir",
            format!("{}: {e}", dd.display()),
            Some("create it and give the service user write access, or set data_dir"),
        )
        .code("data_dir"),
    }
}

fn tempfile_probe(dir: &std::path::Path) -> std::io::Result<u64> {
    let p = dir.join(".linkwatch-write-test");
    std::fs::write(&p, b"x")?;
    std::fs::remove_file(&p)?;
    lw_store::free_bytes(dir).ok_or_else(|| std::io::Error::other("statvfs failed"))
}

/// Time sync matters for correlating with router logs and multi-observer compare.
/// For chrony, ask the daemon: a running chronyd that lost its servers is not synchronized (H10).
pub(crate) fn clock() -> Item {
    let sync = lw_sense::host::clock_sync_source();
    let chrony = (sync == Some("chrony")).then(lw_sense::host::chrony_tracking).flatten();
    let (lvl, detail, fix) = match (sync, chrony) {
        (Some(_), Some(t)) if !t.synced => (
            Level::Warn,
            format!("chrony runs but is not synchronized (stratum {})", t.stratum),
            Some("check `chronyc sources`: the NTP servers are not reachable"),
        ),
        (Some(_), Some(t)) => {
            let big = t.max_error_s > 0.1;
            (
                if big { Level::Warn } else { Level::Ok },
                format!(
                    "NTP synchronized (chrony, stratum {}, offset {:+.1} ms, max error {:.1} ms)",
                    t.stratum,
                    t.offset_s * 1e3,
                    t.max_error_s * 1e3
                ),
                big.then_some("the clock error is above 100 ms; cross-device comparisons will be loose"),
            )
        }
        (Some(src), None) => (Level::Ok, format!("NTP synchronized ({src})"), None),
        (None, _) => (
            Level::Warn,
            "sync state unknown".into(),
            Some("enable chrony or systemd-timesyncd; timestamps are compared across observers and router logs"),
        ),
    };
    let clock_code = match (sync, chrony) {
        (None, _) => "clock_unsynced",
        (Some(_), Some(t)) if !t.synced => "clock_unsynced",
        _ => "clock_loose",
    };
    item(lvl, "clock", detail, fix).code(clock_code)
}

/// Wired reference path (readiness: no_wired_path). An Ethernet line keeps its own code. The line
/// without one (no carrier) says that the reference is gone, when no cable path is `ok`.
pub(crate) fn wired_path(ifaces: &[(String, IfaceRole)], out: &mut Vec<Item>) {
    let cable = |i: &Item| i.name.starts_with("iface ") && i.name.ends_with("(Ethernet)");
    if !out.iter().any(|i| cable(i) && i.level == Level::Ok) {
        for it in out.iter_mut().filter(|i| cable(i) && i.level == Level::Warn && i.code.is_empty()) {
            it.code = "no_wired_path";
        }
    }
    if !ifaces.iter().any(|(_, r)| *r == IfaceRole::Ethernet) {
        out.push(
            item(
                Level::Warn,
                "wired path",
                "no Ethernet interface is monitored",
                Some("connect a cable to a router LAN port (or list the NIC under [[interfaces]]) so Wi-Fi can be compared with a wired path"),
            )
            .code("no_wired_path"),
        );
    }
}

/// Web port. `listen` is the resolved address (`Web::resolve`). A port that the running linkwatch
/// service holds is not a problem: only another program on it gets the warning.
pub(crate) fn web_port(cfg: &Config, listen: std::net::SocketAddr) -> Option<Item> {
    if !cfg.web.enabled {
        return None;
    }
    Some(match std::net::TcpListener::bind(listen) {
        Ok(_) => item(Level::Ok, "web port", listen.to_string(), None),
        Err(_) if crate::web_access::ui_answers(listen) == crate::web_access::UiAnswer::Linkwatch => {
            item(Level::Ok, "web port", format!("{listen} (the running linkwatch service)"), None)
        }
        Err(e) => {
            item(Level::Warn, "web port", format!("{listen}: {e}"), Some("change [web] listen; the monitor still runs without the UI"))
        }
    })
}
