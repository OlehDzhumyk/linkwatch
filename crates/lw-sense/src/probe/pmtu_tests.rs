//! Spec §4 and §7: the PMTU probe records raw rows per size, stops at the first size with all
//! answers, sends at most 18 packets, and makes no decision.

use super::*;

/// A fake path: sizes up to `mtu` answer; larger sizes are lost, refused by the host (`local`),
/// or answered with "fragmentation needed" (`frag`).
struct Path {
    mtu: u16,
    local_mtu: u16,
    frag: bool,
    sent: Vec<u16>,
    slept: Duration,
    cancel_after: Option<usize>,
    /// The echo with this number (from 1) gets a socket error.
    fail_at: Option<usize>,
}

impl Path {
    fn new(mtu: u16) -> Self {
        Self { mtu, local_mtu: 1500, frag: false, sent: Vec::new(), slept: Duration::ZERO, cancel_after: None, fail_at: None }
    }
}

impl PmtuIo for Path {
    async fn echo(&mut self, size: u16) -> PmtuEcho {
        if self.fail_at == Some(self.sent.len() + 1) {
            return PmtuEcho::Failed("permission");
        }
        if size > self.local_mtu {
            return PmtuEcho::LocalEmsgsize;
        }
        self.sent.push(size);
        match size {
            s if s <= self.mtu => PmtuEcho::Reply,
            _ if self.frag => PmtuEcho::FragNeeded(self.mtu),
            _ => PmtuEcho::Lost,
        }
    }

    async fn sleep(&mut self, d: Duration) {
        self.slept += d;
    }

    fn cancelled(&self) -> bool {
        self.cancel_after.is_some_and(|n| self.sent.len() >= n)
    }
}

fn outcome(p: &mut Path) -> PmtuOutcome {
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    rt.block_on(sizes(p))
}

fn run(p: &mut Path) -> Vec<PmtuSize> {
    outcome(p).sizes
}

fn rows(r: &[PmtuSize]) -> Vec<(u16, u8, u8, bool, Option<u16>)> {
    r.iter().map(|s| (s.size, s.sent, s.answered, s.local_emsgsize, s.frag_needed_mtu)).collect()
}

#[test]
fn a_clean_1500_path_stops_at_the_first_size() {
    let mut p = Path::new(1500);
    assert_eq!(rows(&run(&mut p)), vec![(1500, 3, 3, false, None)]);
    assert_eq!(p.sent.len(), 3);
    assert_eq!(p.slept, PMTU_SEND_GAP * 2, "100 ms between the sends");
}

/// Scenario 5 of task 0226 (PPPoE line, no "fragmentation needed"): 1500 lost 3 of 3, 1492
/// answers. Raw rows only; the event has no decision field.
#[test]
fn a_pppoe_line_without_frag_needed_gives_the_raw_rows() {
    let r = run(&mut Path::new(1492));
    assert_eq!(rows(&r), vec![(1500, 3, 0, false, None), (1492, 3, 3, false, None)]);
}

#[test]
fn frag_needed_keeps_the_next_hop_mtu() {
    let mut p = Path::new(1492);
    p.frag = true;
    assert_eq!(rows(&run(&mut p))[0], (1500, 3, 0, false, Some(1492)));
}

/// Spec §7 "host interface MTU 1400 (VPN)": rows of 1500 to 1460 show `local_emsgsize` and send
/// nothing; 1400 answers.
#[test]
fn a_small_host_mtu_shows_local_emsgsize_and_sends_nothing() {
    let mut p = Path::new(1500);
    p.local_mtu = 1400;
    let r = run(&mut p);
    assert_eq!(
        rows(&r),
        vec![
            (1500, 0, 0, true, None),
            (1492, 0, 0, true, None),
            (1480, 0, 0, true, None),
            (1460, 0, 0, true, None),
            (1400, 3, 3, false, None)
        ]
    );
    assert_eq!(p.sent, vec![1400; 3]);
}

/// Nothing answers: every size is tried, 18 packets, never more.
#[test]
fn at_most_18_packets_per_target() {
    let mut p = Path::new(0);
    let r = run(&mut p);
    assert_eq!(r.len(), 6);
    assert_eq!(p.sent.len() as u32, PMTU_MAX_PACKETS);
    assert!(r.iter().all(|s| s.sent == 3 && s.answered == 0));
}

#[test]
fn a_cancel_ends_the_probe() {
    let mut p = Path::new(0);
    p.cancel_after = Some(4);
    let r = run(&mut p);
    assert_eq!(rows(&r), vec![(1500, 3, 0, false, None), (1492, 1, 0, false, None)]);
}

/// Review 0226 f5: a socket error (no permission for the ping socket) ends the probe and names its
/// code, so an empty `sizes` list says why. A cancel or a full probe has no code.
#[test]
fn a_socket_error_names_its_code() {
    let mut p = Path::new(1500);
    p.fail_at = Some(1);
    let out = outcome(&mut p);
    assert_eq!((out.sizes, out.error), (vec![], Some("permission")), "an error at the first send");
    let mut p = Path::new(0);
    p.fail_at = Some(5);
    let out = outcome(&mut p);
    assert_eq!(rows(&out.sizes), vec![(1500, 3, 0, false, None), (1492, 1, 0, false, None)]);
    assert_eq!(out.error, Some("permission"), "an error after some rows");
    let mut p = Path::new(0);
    p.cancel_after = Some(4);
    assert_eq!(outcome(&mut p).error, None, "a cancel is not a socket error");
    assert_eq!(outcome(&mut Path::new(1500)).error, None);
}

/// The stored event has no decision (spec §9 item 2): no `black_hole` key in its JSON.
#[test]
fn the_event_has_no_decision_field() {
    let ev = crate::model::PmtuEvent {
        iface: "eth0".into(),
        trigger: crate::model::PmtuTrigger::DeepStart,
        target_role: crate::model::PmtuRole::Internet,
        sizes: run(&mut Path::new(1492)),
        error: None,
    };
    let text = serde_json::to_string(&ev).unwrap();
    assert!(!text.contains("black_hole"), "{text}");
    assert!(!text.contains("mtu\":"), "no derived MTU: {text}");
}
