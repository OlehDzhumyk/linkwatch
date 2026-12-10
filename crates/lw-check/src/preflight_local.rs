//! Local checks of `check`: data dir, clock sync, wired path, web port.

use crate::text::local as t;
use crate::text::report::VALUE;
use crate::{Level, Line, item};
use lw_config::Config;
use lw_model::IfaceRole;

/// Storage.
pub(crate) fn data_dir(cfg: &Config) -> Line {
    let dd = &cfg.data_dir;
    match std::fs::create_dir_all(dd).and_then(|_| tempfile_probe(dd)) {
        Ok(free) => {
            let lvl = if free < cfg.storage.min_free_bytes { Level::Warn } else { Level::Ok };
            let detail = t::DATA_DIR_OK.arg("dir", dd.display()).arg("gb", format!("{:.1}", free as f64 / 1e9));
            item(lvl, t::DATA_DIR_NAME.p(), detail, (lvl != Level::Ok).then(|| t::DATA_DIR_LOW_FIX.p())).code("disk_low")
        }
        Err(e) => {
            let detail = t::DATA_DIR_ERR.arg("dir", dd.display()).arg("err", e);
            item(Level::Fail, t::DATA_DIR_NAME.p(), detail, Some(t::DATA_DIR_ERR_FIX.p())).code("data_dir")
        }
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
pub(crate) fn clock() -> Line {
    let sync = lw_sense::host::clock_sync_source();
    let chrony = (sync == Some("chrony")).then(lw_sense::host::chrony_tracking).flatten();
    let (lvl, detail, fix) = match (sync, chrony) {
        (Some(_), Some(c)) if !c.synced => {
            (Level::Warn, t::CLOCK_CHRONY_UNSYNCED.arg("stratum", c.stratum), Some(t::CLOCK_CHRONY_UNSYNCED_FIX.p()))
        }
        (Some(_), Some(c)) => {
            let big = c.max_error_s > 0.1;
            let detail = t::CLOCK_CHRONY
                .arg("stratum", c.stratum)
                .arg("offset", format!("{:+.1}", c.offset_s * 1e3))
                .arg("error", format!("{:.1}", c.max_error_s * 1e3));
            (if big { Level::Warn } else { Level::Ok }, detail, big.then(|| t::CLOCK_LOOSE_FIX.p()))
        }
        (Some(src), None) => (Level::Ok, t::CLOCK_SYNCED.arg("source", src), None),
        (None, _) => (Level::Warn, t::CLOCK_UNKNOWN.p(), Some(t::CLOCK_UNKNOWN_FIX.p())),
    };
    let clock_code = match (sync, chrony) {
        (None, _) => "clock_unsynced",
        (Some(_), Some(c)) if !c.synced => "clock_unsynced",
        _ => "clock_loose",
    };
    item(lvl, t::CLOCK_NAME.p(), detail, fix).code(clock_code)
}

/// Wired reference path (readiness: no_wired_path). An Ethernet line keeps its own code. The line
/// without one (no carrier) says that the reference is gone, when no cable path is `ok`.
pub(crate) fn wired_path(ifaces: &[(String, IfaceRole)], out: &mut Vec<Line>) {
    let cable = |i: &Line| i.name.starts_with("iface ") && i.name.ends_with("(Ethernet)");
    if !out.iter().any(|i| cable(i) && i.level == Level::Ok) {
        for it in out.iter_mut().filter(|i| cable(i) && i.level == Level::Warn && i.code.is_empty()) {
            it.set_code("no_wired_path");
        }
    }
    if !ifaces.iter().any(|(_, r)| *r == IfaceRole::Ethernet) {
        out.push(item(Level::Warn, t::WIRED_NAME.p(), t::WIRED_NONE.p(), Some(t::WIRED_FIX.p())).code("no_wired_path"));
    }
}

/// Web port. `listen` is the resolved address (`Web::resolve`). A port that the running linkwatch
/// service holds is not a problem: only another program on it gets the warning.
pub(crate) fn web_port(cfg: &Config, listen: std::net::SocketAddr) -> Option<Line> {
    if !cfg.web.enabled {
        return None;
    }
    Some(match std::net::TcpListener::bind(listen) {
        Ok(_) => item(Level::Ok, t::PORT_NAME.p(), VALUE.arg("v", listen), None),
        Err(_) if crate::web_access::ui_answers(listen) == crate::web_access::UiAnswer::Linkwatch => {
            item(Level::Ok, t::PORT_NAME.p(), t::PORT_OURS.arg("listen", listen), None)
        }
        Err(e) => item(Level::Warn, t::PORT_NAME.p(), t::PORT_BUSY.arg("listen", listen).arg("err", e), Some(t::PORT_BUSY_FIX.p())),
    })
}
