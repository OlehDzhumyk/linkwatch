//! Task 0593: a trigger that the kernel refused leaves nothing in the scan watch.

use super::*;
use lw_sense::wifi::ScanEdge;

/// No such interface on a test host: the index comes from the map.
const WLO: &str = "wlfake0";
const WLO_IDX: u32 = 3;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// One scan event of `WLO`.
struct Edge(ScanEdge);

impl ScanSource for Edge {
    fn next_events(&mut self) -> anyhow::Result<Vec<ScanEvent>> {
        Ok(vec![ScanEvent { ifindex: WLO_IDX, edge: self.0 }])
    }
}

/// How the kernel answers our trigger, and the start event that it sends before the answer.
struct Kernel {
    watch: ScanWatch,
    start_at: Option<u64>,
    answer: fn() -> anyhow::Result<()>,
}

impl ScanTrigger for Kernel {
    fn trigger_scan(&mut self, _: &str) -> anyhow::Result<()> {
        if let Some(at) = self.start_at {
            listen_once(&self.watch, &mut Edge(ScanEdge::Start), || ms(at))?;
        }
        (self.answer)()
    }
}

fn refused() -> anyhow::Result<()> {
    anyhow::bail!("needs CAP_NET_ADMIN")
}

/// The error of nl80211 while a scan runs: EBUSY, 16 on Linux.
fn busy() -> anyhow::Result<()> {
    Err(anyhow::Error::from(std::io::Error::from_raw_os_error(16)).context("TRIGGER_SCAN"))
}

/// The kernel took the trigger, and its answer did not come in time.
fn no_answer() -> anyhow::Result<()> {
    Err(anyhow::anyhow!("netlink reply timed out").context(wifi::netlink::NoAnswer).context("TRIGGER_SCAN"))
}

#[test]
fn a_scan_after_a_trigger_that_the_kernel_refused_is_external() {
    // (case, the start before the answer, the answer, our step is `Ok`, a start at +500 ms, external)
    type Row = (&'static str, Option<u64>, fn() -> anyhow::Result<()>, bool, bool, bool);
    let rows: [Row; 8] = [
        ("refused, then a scan of another program", None, refused, false, true, true),
        ("a scan of another program just before the refusal", Some(10_001), refused, false, false, true),
        ("another scan runs, then the next one of another program", None, busy, true, true, true),
        ("another scan started just before our trigger", Some(10_001), busy, true, false, true),
        ("no answer, the start came before the timeout: our scan", Some(10_020), no_answer, false, false, false),
        ("no answer, the start comes late: our scan", None, no_answer, false, true, false),
        ("taken: our scan", Some(10_020), || Ok(()), true, false, false),
        ("taken, the event comes late: our scan", None, || Ok(()), true, true, false),
    ];
    for (case, start_at, answer, ok, later, external) in rows {
        let watch = ScanWatch::default();
        watch.reindex(HashMap::from([(WLO_IDX, WLO.to_string())]));
        watch.set_up(true);
        let mut nl = Kernel { watch: watch.clone(), start_at, answer };
        assert_eq!(trigger_own_scan(&watch, &mut nl, WLO, || ms(10_000)).is_ok(), ok, "{case}");
        if later {
            listen_once(&watch, &mut Edge(ScanEdge::Start), || ms(10_500)).unwrap();
        }
        assert_eq!(watch.of_tick(ms(10_000), ms(10_900)).of(WLO), Some(Some(external)), "{case}");
    }
}
