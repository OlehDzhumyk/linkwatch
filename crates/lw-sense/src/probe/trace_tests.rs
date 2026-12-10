//! Spec §3 and §7: the limits of one trace (36 packets, 5000 ms, the send gap, the stops) on a
//! fake socket with a virtual clock.

use super::*;
use crate::model::HopClass;
use std::collections::HashMap;

const TARGET: Ipv4Addr = Ipv4Addr::new(9, 9, 9, 9);
const GW: Ipv4Addr = Ipv4Addr::new(192, 168, 0, 1);

fn ctx() -> HopCtx {
    HopCtx { gateway: Some(GW), subnet: Some((Ipv4Addr::new(192, 168, 0, 42), 24)), isp_hop: Some(Ipv4Addr::new(10, 1, 1, 1)) }
}

/// What a TTL answers: per probe, the responder and its RTT in ms; `None` is lost.
type Plan = HashMap<u8, Vec<Option<(Ipv4Addr, HopAnswer, u64)>>>;

/// A fake socket: a virtual clock that each probe and sleep moves on.
struct Fake {
    plan: Plan,
    /// The answer of a TTL that the plan does not name.
    default: Option<(Ipv4Addr, HopAnswer, u64)>,
    now: Duration,
    sends: Vec<(u8, Duration)>,
    probes_of: HashMap<u8, usize>,
    fail_at: Option<usize>,
    cancel_after: Option<usize>,
}

impl Fake {
    fn new(plan: Plan) -> Self {
        Self { plan, default: None, now: Duration::ZERO, sends: Vec::new(), probes_of: HashMap::new(), fail_at: None, cancel_after: None }
    }
}

impl TraceIo for Fake {
    async fn probe(&mut self, ttl: u8, timeout: Duration) -> Result<Option<TtlAnswer>, &'static str> {
        self.sends.push((ttl, self.now));
        if self.fail_at == Some(self.sends.len()) {
            return Err("send_failed");
        }
        let i = self.probes_of.entry(ttl).or_default();
        let ans = self.plan.get(&ttl).map_or(self.default, |v| v.get(*i).copied().flatten());
        *i += 1;
        match ans {
            Some((from, kind, ms)) if Duration::from_millis(ms) <= timeout => {
                self.now += Duration::from_millis(ms);
                Ok(Some(TtlAnswer { from, kind, rtt: Duration::from_millis(ms) }))
            }
            _ => {
                self.now += timeout;
                Ok(None)
            }
        }
    }

    async fn sleep(&mut self, d: Duration) {
        self.now += d;
    }

    fn elapsed(&self) -> Duration {
        self.now
    }

    fn cancelled(&self) -> bool {
        self.cancel_after.is_some_and(|n| self.sends.len() >= n)
    }
}

fn run(fake: &mut Fake) -> TraceOutcome {
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(walk(fake, &ctx()))
}

fn te(a: [u8; 4], ms: u64) -> Option<(Ipv4Addr, HopAnswer, u64)> {
    Some((Ipv4Addr::from(a), HopAnswer::TimeExceeded, ms))
}

/// Every TTL answers fast, the target never: 12 TTLs x 3 = 36 packets, stop `max_hops`, and the
/// sends are at least 100 ms apart.
#[test]
fn at_most_36_packets_and_the_send_gap() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 1);
    let out = run(&mut f);
    assert_eq!(out.packets, TRACE_MAX_PACKETS);
    assert_eq!(f.sends.len(), 36);
    assert_eq!(out.hops.len(), 12);
    assert_eq!(out.stop, TraceStop::MaxHops);
    assert!(f.sends.windows(2).all(|w| w[1].1 - w[0].1 >= TRACE_SEND_GAP), "{:?}", f.sends);
    assert!(out.duration_ms <= 5000, "{}", out.duration_ms);
}

/// No answer at all: each echo waits its timeout, and the trace ends at 5000 ms (spec §3), before
/// the 4 silent hops (12 s).
#[test]
fn at_most_5000_ms() {
    let mut f = Fake::new(Plan::new());
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Timeout);
    assert_eq!(out.duration_ms, 5000);
    assert!(f.sends.last().unwrap().1 < TRACE_MAX_DURATION);
    assert_eq!(out.packets, 5, "5 echoes of 1000 ms");
    assert_eq!(out.hops.iter().map(|h| (h.ttl, h.sent, h.answered)).collect::<Vec<_>>(), vec![(1, 3, 0), (2, 2, 0)]);
}

/// Slow answers (900 ms each) also end at 5000 ms, never later.
#[test]
fn slow_answers_end_at_5000_ms() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 900);
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Timeout);
    assert!(out.duration_ms <= 5000, "{}", out.duration_ms);
}

/// Spec §7 "WAN dead": hop 1 is the gateway, then silence; recorded as is, no address of the gateway.
#[test]
fn a_dead_wan_shows_the_gateway_then_silence() {
    let mut plan = Plan::new();
    plan.insert(1, vec![te(GW.octets(), 2), te(GW.octets(), 2), te(GW.octets(), 2)]);
    plan.insert(2, vec![None, None, None]);
    // Fast losses: a fake timeout of 1000 ms for each; the trace ends by time.
    let out = run(&mut Fake::new(plan));
    assert_eq!(out.hops[0].class, HopClass::Gateway);
    assert_eq!(out.hops[0].addr, None, "a gateway address is never stored");
    assert_eq!(out.hops[0].answered, 3);
    assert!(out.hops[1..].iter().all(|h| h.class == HopClass::None && h.addr.is_none()));
    assert!(matches!(out.stop, TraceStop::Timeout | TraceStop::Silent));
}

/// The target answers at TTL 4: stop `reached` at once; the rows and classes as the table says.
#[test]
fn the_target_stops_the_walk_and_each_row_has_its_class() {
    let mut plan = Plan::new();
    plan.insert(1, vec![te(GW.octets(), 1); 3]);
    plan.insert(2, vec![te([10, 1, 1, 1], 8), None, te([10, 1, 1, 1], 10)]);
    plan.insert(3, vec![te([100, 70, 0, 1], 9), te([62, 40, 112, 1], 11), te([100, 70, 0, 1], 9)]);
    plan.insert(4, vec![Some((TARGET, HopAnswer::EchoReply, 12))]);
    let mut f = Fake::new(plan);
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Reached);
    assert_eq!(out.packets, 10);
    let rows: Vec<_> = out.hops.iter().map(|h| (h.ttl, h.class, h.addr, h.sent, h.answered, h.other)).collect();
    assert_eq!(
        rows,
        vec![
            (1, HopClass::Gateway, None, 3, 3, false),
            (2, HopClass::IspHop, Some(Ipv4Addr::new(10, 1, 1, 1)), 3, 2, false),
            (3, HopClass::Cgnat, None, 3, 3, true),
            (4, HopClass::Public, Some(TARGET), 1, 1, false),
        ]
    );
    assert_eq!(out.hops[1].rtt_ms, Some(9.0), "median of 8 and 10");
    assert_eq!(out.hops[3].kind, Some(HopAnswer::EchoReply));
}

/// Spec §7 "ICMP rate limit at a middle hop": hop 3 answers 1 of 3, later hops 3 of 3; recorded as is.
#[test]
fn a_rate_limited_middle_hop_is_recorded_as_is() {
    let mut plan = Plan::new();
    plan.insert(3, vec![None, te([62, 40, 112, 3], 5), None]);
    let mut f = Fake::new(plan);
    f.default = te([62, 40, 112, 1], 1);
    let out = run(&mut f);
    assert_eq!((out.hops[2].sent, out.hops[2].answered), (3, 1));
    assert!(out.hops[3..].iter().all(|h| h.answered == h.sent && h.sent > 0), "{:?}", out.hops);
    assert_eq!(out.hops[3].answered, 3);
}

/// 4 silent TTLs in a row stop the walk (`silent`) when time is left: fast losses.
#[test]
fn four_silent_hops_stop_the_walk() {
    struct FastLoss(Fake);
    impl TraceIo for FastLoss {
        async fn probe(&mut self, ttl: u8, _t: Duration) -> Result<Option<TtlAnswer>, &'static str> {
            self.0.probe(ttl, Duration::from_millis(1)).await
        }
        async fn sleep(&mut self, d: Duration) {
            self.0.now += d;
        }
        fn elapsed(&self) -> Duration {
            self.0.now
        }
        fn cancelled(&self) -> bool {
            false
        }
    }
    let mut plan = Plan::new();
    plan.insert(1, vec![te(GW.octets(), 1); 3]);
    let mut f = FastLoss(Fake::new(plan));
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let out = rt.block_on(walk(&mut f, &ctx()));
    assert_eq!(out.stop, TraceStop::Silent);
    assert_eq!(out.hops.len(), 5, "hop 1 and 4 silent hops");
    assert_eq!(out.packets, 15);
}

/// Spec §7 "deep ends during a trace" and "run stops": stop `cancelled`, the rows so far are kept.
#[test]
fn a_cancel_ends_the_trace_and_keeps_the_rows() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 1);
    f.cancel_after = Some(4);
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Cancelled);
    assert_eq!(out.packets, 4);
    assert_eq!(out.hops.iter().map(|h| h.sent).collect::<Vec<_>>(), vec![3, 1]);
}

#[test]
fn a_socket_error_ends_the_trace() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 1);
    f.fail_at = Some(2);
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Error);
    assert_eq!(out.hops.len(), 1);
}

/// Spec §7 "load balancing at one TTL": `other` is set; class and address of the first answer.
#[test]
fn load_balancing_keeps_the_first_answer() {
    let mut plan = Plan::new();
    plan.insert(1, vec![te([62, 40, 112, 7], 3), te([10, 9, 9, 9], 3), None]);
    let out = run(&mut Fake::new(plan));
    let h = &out.hops[0];
    assert_eq!((h.class, h.addr, h.other), (HopClass::Public, Some(Ipv4Addr::new(62, 40, 112, 7)), true));
}
