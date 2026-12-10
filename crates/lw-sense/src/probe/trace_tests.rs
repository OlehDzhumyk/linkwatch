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
    rt.block_on(walk(fake, &ctx(), TARGET))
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

/// Answers that come just inside the echo timeout (290 ms each): the trace ends at 5000 ms (spec
/// §3); the last echo gets only the time that is left.
#[test]
fn at_most_5000_ms() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 290);
    let out = run(&mut f);
    assert_eq!(out.stop, TraceStop::Timeout);
    assert_eq!(out.duration_ms, 5000);
    assert!(f.sends.last().unwrap().1 < TRACE_MAX_DURATION);
    assert_eq!(out.packets, 18, "17 answers of 290 ms, then 70 ms left for the 18th echo");
}

/// No answer at all: 4 silent hops of 3 echoes of 300 ms end the walk `silent` at 3600 ms
/// (review 0226 f2: with 1000 ms per echo the trace ended `timeout` after 5 echoes).
#[test]
fn no_answer_at_all_ends_silent() {
    let out = run(&mut Fake::new(Plan::new()));
    assert_eq!((out.stop, out.duration_ms, out.packets), (TraceStop::Silent, 3600, 12));
    assert_eq!(out.hops.iter().map(|h| (h.ttl, h.sent, h.answered)).collect::<Vec<_>>(), vec![(1, 3, 0), (2, 3, 0), (3, 3, 0), (4, 3, 0)]);
}

/// Answers later than the 300 ms echo timeout (900 ms each) count as lost: the walk ends `silent`
/// inside 5000 ms, never later.
#[test]
fn answers_after_the_echo_timeout_count_as_lost() {
    let mut f = Fake::new(Plan::new());
    f.default = te([62, 40, 112, 1], 900);
    let out = run(&mut f);
    assert_eq!((out.stop, out.duration_ms), (TraceStop::Silent, 3600));
    assert!(out.hops.iter().all(|h| h.answered == 0));
}

/// Spec §7 "WAN dead" (review 0226 f2): hop 1 is the gateway, then 4 silent hops; the walk ends
/// `silent`, not `timeout`, inside 5000 ms: 300 ms for hop 1 (send gap) + 12 x 300 ms. Recorded as
/// is, no address of the gateway.
#[test]
fn a_dead_wan_shows_the_gateway_then_silence() {
    let mut plan = Plan::new();
    plan.insert(1, vec![te(GW.octets(), 2), te(GW.octets(), 2), te(GW.octets(), 2)]);
    let out = run(&mut Fake::new(plan));
    assert_eq!(out.hops[0].class, HopClass::Gateway);
    assert_eq!(out.hops[0].addr, None, "a gateway address is never stored");
    assert_eq!(out.hops[0].answered, 3);
    assert!(out.hops[1..].iter().all(|h| h.class == HopClass::None && h.addr.is_none()));
    assert_eq!((out.stop, out.hops.len(), out.packets, out.duration_ms), (TraceStop::Silent, 5, 15, 3900));
}

/// 3 silent hops do not stop the walk: the target answers at TTL 4, inside 5000 ms.
#[test]
fn three_silent_hops_then_the_target() {
    let mut plan = Plan::new();
    plan.insert(4, vec![Some((TARGET, HopAnswer::EchoReply, 20))]);
    let out = run(&mut Fake::new(plan));
    assert_eq!((out.stop, out.packets, out.duration_ms), (TraceStop::Reached, 10, 2720));
    assert_eq!(out.hops.iter().map(|h| h.answered).collect::<Vec<_>>(), vec![0, 0, 0, 1]);
}

/// Review 0226 f6: an "unreachable" answer from the target stops the walk (`reached`: the echo
/// came to the target host); one from a router on the way does not.
#[test]
fn an_unreachable_from_the_target_stops_the_walk() {
    let unreach = |a: Ipv4Addr| Some((a, HopAnswer::Unreachable, 5));
    let mut plan = Plan::new();
    plan.insert(1, vec![te(GW.octets(), 1); 3]);
    plan.insert(2, vec![unreach(Ipv4Addr::new(62, 40, 112, 2)); 3]);
    plan.insert(3, vec![unreach(TARGET); 3]);
    let out = run(&mut Fake::new(plan));
    assert_eq!((out.stop, out.packets), (TraceStop::Reached, 7));
    assert_eq!(
        out.hops.iter().map(|h| (h.ttl, h.answered, h.kind)).collect::<Vec<_>>(),
        vec![(1, 3, Some(HopAnswer::TimeExceeded)), (2, 3, Some(HopAnswer::Unreachable)), (3, 1, Some(HopAnswer::Unreachable)),]
    );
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
    let out = rt.block_on(walk(&mut f, &ctx(), TARGET));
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
    assert_eq!((out.packets, out.error), (4, None));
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
    assert_eq!(out.error, Some("send_failed"), "review 0226 f5: the code of the socket error");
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
