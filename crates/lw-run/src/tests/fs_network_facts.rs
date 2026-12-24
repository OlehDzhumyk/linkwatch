//! What the `fs_` tests of the run service share: a `Ctx` and a read of its live feed.

use crate::Ctx;
use crate::config::Config;
use crate::model::{Envelope, EventKind, IfaceRole, Record, SessionMeta};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, watch};

type Feed = broadcast::Receiver<Arc<Envelope>>;

/// A `Ctx` with the wired interfaces `ifaces` and the session in `dir`.
pub(crate) async fn ctx_on(dir: &Path, ifaces: &[&str], mut cfg: Config) -> (Ctx, watch::Sender<bool>) {
    cfg.data_dir = dir.to_path_buf();
    let meta = SessionMeta {
        v: 1,
        session: "facts".into(),
        started: chrono::Utc::now(),
        host: "test".into(),
        version: "0.0.0".into(),
        point: None,
        label: None,
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    };
    let live = crate::live::Live::new();
    let (store, _) = crate::store::open(dir, meta, &cfg.storage, live.clone(), Arc::new(|| false)).await.unwrap();
    let (stop, shutdown) = watch::channel(false);
    let ctx = Ctx {
        cfg: Arc::new(cfg),
        store: Arc::new(store),
        live,
        ifaces: crate::hot_add::IfaceList::new(ifaces.iter().map(|n| (n.to_string(), IfaceRole::Ethernet)).collect()),
        hot_add: None,
        isp_hop: Default::default(),
        speedtest: Default::default(),
        scanning_ifaces: Default::default(),
        scans: Default::default(),
        last_tick_mono: Default::default(),
        shutdown,
        started_mono: 0,
        security: Arc::new(Mutex::new(crate::security::SecurityMonitor::new())),
        fingerprint: Default::default(),
        notifier: None,
        evidence: Default::default(),
        readers: Default::default(),
    };
    (ctx, stop)
}

/// The next record of the feed that `pick` takes.
pub(crate) async fn next<T>(feed: &mut Feed, mut pick: impl FnMut(&Record) -> Option<T>) -> T {
    let wait = async {
        loop {
            if let Some(found) = pick(&feed.recv().await.expect("the live feed").rec) {
                return found;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(20), wait).await.expect("no record on the live feed")
}

/// The events on the feed up to now: a marker note goes through the same queue and ends the read.
pub(crate) async fn events_so_far(ctx: &Ctx, feed: &mut Feed) -> Vec<EventKind> {
    const MARK: &str = "end of the read";
    ctx.emit(EventKind::Note { text: MARK.into() });
    let mut events = Vec::new();
    next(feed, |rec| match rec {
        Record::Event(EventKind::Note { text }) if text == MARK => Some(()),
        Record::Event(ev) => {
            events.push(ev.clone());
            None
        }
        _ => None,
    })
    .await;
    events
}
