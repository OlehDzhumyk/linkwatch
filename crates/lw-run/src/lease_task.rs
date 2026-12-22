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

fn lease_iface<'a>(name: &'a str, l: &LinkState) -> LeaseIface<'a> {
    LeaseIface { name, ifindex: link::ifindex_sysfs(name).known(), ipv4: l.ipv4, gateway: l.gateway }
}

fn check_all(watch: &mut LeaseWatch, ifaces: &[(String, IfaceRole)]) -> Vec<EventKind> {
    let now = SystemTime::now();
    // Without a read link the address of the path is not known, so its lease is not judged.
    ifaces.iter().filter_map(|(name, _)| watch.check(&lease_iface(name, &link::read_with(name, false)?), now)).collect()
}

/// The DHCP server of a path, for the security check: the same reader as the `dhcp_lease` events,
/// so each DHCP client counts (task 0598). It has its own watch, because the server and the network
/// of the path must be read at the same moment: a value from the last lease check can be the
/// server of the network before.
pub(super) struct LeaseServers(Arc<Mutex<LeaseWatch>>);

impl LeaseServers {
    pub(super) fn under(root: &Path) -> Self {
        Self(Arc::new(Mutex::new(LeaseWatch::new(LeaseDirs::under(root)))))
    }

    /// The server of the lease of `name` now; `None` is unknown. After [`CHECK_TIMEOUT`] it is
    /// unknown, and also in each later call until the stuck read ends: at most one thread waits.
    pub(super) async fn of(&self, name: &str, l: &LinkState) -> Option<Ipv4Addr> {
        let (watch, name, l) = (self.0.clone(), name.to_string(), l.clone());
        let read = tokio::task::spawn_blocking(move || {
            let mut watch = watch.try_lock().ok()?;
            let iface = lease_iface(&name, &l);
            watch.check(&iface, SystemTime::now());
            watch.server(&iface)
        });
        tokio::time::timeout(CHECK_TIMEOUT, read).await.ok()?.ok()?
    }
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
