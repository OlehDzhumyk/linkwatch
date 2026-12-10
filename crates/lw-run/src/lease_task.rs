//! The DHCP lease check (task 0425): every [`CHECK_EVERY`] on the blocking pool, so the probe
//! tick never waits for it. The checks run one after another: at most one thread, ever.

use super::*;
use lw_sense::lease::{LeaseDirs, LeaseIface, LeaseWatch};
use std::path::Path;
use std::time::SystemTime;

/// A lease changes rarely, and a check is one `stat` per file when nothing changed.
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// A check reads a few small local files. A longer one means the disk is stuck: say so.
const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

fn check_all(watch: &mut LeaseWatch, ifaces: &[(String, IfaceRole)]) -> Vec<EventKind> {
    let now = SystemTime::now();
    ifaces
        .iter()
        .filter_map(|(name, _)| {
            let l = link::read_with(name, false);
            let iface = LeaseIface { name, ifindex: link::ifindex_sysfs(name), ipv4: l.ipv4, gateway: l.gateway };
            watch.check(&iface, now)
        })
        .collect()
}

pub(super) async fn lease_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let mut watch = LeaseWatch::new(LeaseDirs::under(Path::new("/")));
    loop {
        let ifaces = ctx.ifaces.get();
        let mut job = tokio::task::spawn_blocking(move || {
            let events = check_all(&mut watch, &ifaces);
            (watch, events)
        });
        let done = match tokio::time::timeout(CHECK_TIMEOUT, &mut job).await {
            Ok(done) => done,
            Err(_) => {
                warn!("the DHCP lease check takes over {CHECK_TIMEOUT:?}; waiting for it");
                tokio::select! {
                    done = &mut job => done,
                    _ = rx.wait_for(|stop| *stop) => return Ok(()),
                }
            }
        };
        let (back, events) = done.context("lease thread")?;
        watch = back;
        ctx.emit_all(events);
        if sleep_or_stop(&mut rx, CHECK_EVERY).await {
            return Ok(());
        }
    }
}
