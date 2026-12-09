//! Rows of docs/FAILURE-SCENARIOS.md about network facts, on the run service. No probe leaves the
//! host: every socket is bound to the loopback interface.

use crate::config::Config;
use crate::model::{Envelope, EventKind, IfaceRole, Record, Sample, SessionMeta};
use crate::{Ctx, Summary};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, watch};

type Feed = broadcast::Receiver<Arc<Envelope>>;

/// A `Ctx` with the one interface `iface` and the session in `dir`.
pub(crate) async fn ctx_on(dir: &Path, iface: &str, mut cfg: Config) -> (Ctx, watch::Sender<bool>) {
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
    };
    let live = crate::live::Live::new();
    let (store, _) = crate::store::open(dir, meta, &cfg.storage, live.clone()).await.unwrap();
    let (stop, shutdown) = watch::channel(false);
    let ctx = Ctx {
        cfg: Arc::new(cfg),
        store: Arc::new(store),
        live,
        ifaces: Arc::new(vec![(iface.to_string(), IfaceRole::Ethernet)]),
        isp_hop: Default::default(),
        speedtest: Default::default(),
        scanning_ifaces: Default::default(),
        last_tick_mono: Default::default(),
        shutdown,
        started_mono: 0,
        security: Arc::new(Mutex::new(crate::security::SecurityMonitor::new())),
        fingerprint: Default::default(),
        notifier: None,
    };
    (ctx, stop)
}

/// The next record of the feed that `pick` takes.
async fn next<T>(feed: &mut Feed, mut pick: impl FnMut(&Record) -> Option<T>) -> T {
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

/// B11, the run side: with both interfaces in one subnet, replies of one gateway address from two
/// MACs mean that the paths are mixed (ARP flux) or that there are two routers.
#[tokio::test]
async fn fs_b11_one_gateway_with_two_macs_on_two_interfaces_is_a_security_event() {
    let gateway = Ipv4Addr::new(192, 0, 2, 1);
    let (a, b) = ("02:00:00:00:00:01", "02:00:00:00:00:02");
    for (case, mac_of_second, events) in [("two MACs", b, 1), ("one MAC", a, 0)] {
        let d = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(d.path(), "lo", Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        for (iface, mac) in [("wlo1", a), ("eth0", mac_of_second)] {
            let found = ctx.security.lock().unwrap().check_gateway_mac(iface, gateway, mac);
            ctx.emit_all(found);
        }
        let got: Vec<_> = events_so_far(&ctx, &mut feed)
            .await
            .into_iter()
            .map(|ev| match ev {
                EventKind::Security { detector, iface, detail, .. } => (detector, iface, detail),
                other => panic!("{case}: {other:?}"),
            })
            .collect();
        assert_eq!(got.len(), events, "{case}: {got:?}");
        if let Some((detector, iface, detail)) = got.first() {
            assert_eq!((detector.as_str(), iface.as_deref()), ("gateway_mac_change", Some("eth0")), "{case}");
            assert!(detail.contains("different MACs across interfaces"), "{case}: {detail}");
        }
    }
}

/// The first `count` samples of the tick loop with the profile `profile`, on the loopback. The
/// internet target is IPv6, so no ICMP socket opens; TCP and DNS go through the loopback only.
async fn samples_of(profile: &str, count: usize) -> Vec<Sample> {
    let mut cfg = Config::from_toml(&format!("profile = \"{profile}\"")).unwrap();
    cfg.targets.internet = vec![std::net::Ipv6Addr::LOCALHOST.into()];
    cfg.targets.tcp = vec![(Ipv4Addr::LOCALHOST, 9).into()];
    cfg.targets.dns_servers = vec![Ipv4Addr::new(192, 0, 2, 53).into()];
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), "lo", cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    let ticks = tokio::spawn(crate::tick::tick_loop(ctx, Arc::new(Mutex::new(Summary::default()))));
    let mut samples = Vec::new();
    while samples.len() < count {
        samples.push(
            next(&mut feed, |rec| match rec {
                Record::Sample(s) => Some(s.clone()),
                _ => None,
            })
            .await,
        );
    }
    ticks.abort();
    samples
}

/// The middle time between two samples, in milliseconds.
fn period_ms(samples: &[Sample]) -> i64 {
    let at: Vec<_> = samples.iter().filter_map(|s| s.t).collect();
    let mut steps: Vec<i64> = at.windows(2).map(|w| (w[1] - w[0]).num_milliseconds()).collect();
    steps.sort_unstable();
    steps[steps.len() / 2]
}

/// The ticks (by number) whose sample has what `has` looks for.
fn ticks_with(samples: &[Sample], has: impl Fn(&Sample) -> bool) -> Vec<usize> {
    samples.iter().enumerate().filter(|(_, s)| has(s)).map(|(i, _)| i).collect()
}

/// What one profile does in its first ticks.
#[derive(Clone, Copy)]
struct ProfileRow {
    profile: &'static str,
    /// Ticks read.
    ticks: usize,
    period_ms: i64,
    /// The ticks with TCP probes, and the ticks with a DNS query.
    tcp_ticks: &'static [usize],
    dns_ticks: &'static [usize],
}

const PROFILES: [ProfileRow; 3] = [
    ProfileRow { profile: "light", ticks: 7, period_ms: 5000, tcp_ticks: &[0, 6], dns_ticks: &[0, 6] },
    ProfileRow { profile: "standard", ticks: 11, period_ms: 1000, tcp_ticks: &[0, 5, 10], dns_ticks: &[0, 10] },
    ProfileRow { profile: "detailed", ticks: 11, period_ms: 500, tcp_ticks: &[0, 4, 8], dns_ticks: &[0, 10] },
];

/// C5: each profile has its own probe rate, and the bytes that pass the interface are in the
/// samples. It runs in real time (about 30 s: the light profile asks DNS every sixth 5 s tick).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fs_c05_each_profile_has_its_probe_rate_and_samples_count_the_bytes() {
    // A new profile does not compile here until it has a row.
    let _every_profile = |p: crate::config::Profile| match p {
        crate::config::Profile::Light | crate::config::Profile::Standard | crate::config::Profile::Detailed => {}
    };
    let runs = PROFILES.map(|row| samples_of(row.profile, row.ticks));
    for (samples, row) in futures::future::join_all(runs).await.into_iter().zip(PROFILES) {
        let ProfileRow { profile, period_ms: period, tcp_ticks, dns_ticks, .. } = row;
        let got = period_ms(&samples);
        assert!((got - period).abs() <= period / 5, "{profile}: a tick every {got} ms, not {period}");
        assert_eq!(ticks_with(&samples, |s| s.tcp.is_some()), tcp_ticks, "{profile}: TCP probes");
        assert_eq!(ticks_with(&samples, |s| s.dns.is_some()), dns_ticks, "{profile}: DNS queries");
        assert_eq!((samples[0].rx_delta, samples[0].tx_delta), (0, 0), "{profile}: the first tick has nothing to compare with");
        let (rx, tx) = (samples[1].rx_delta, samples[1].tx_delta);
        assert!(rx > 0 && tx > 0, "{profile}: the TCP probe of tick 0 passed the loopback, counted rx={rx} tx={tx}");
    }
}
