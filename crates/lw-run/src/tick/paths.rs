//! The per-path state of the tick loop: classifiers, minute buckets and the carrier memory.

use super::*;

/// The facts of one tick that every sample of the tick gets.
pub(super) struct TickFacts {
    pub(super) at: chrono::DateTime<chrono::Utc>,
    pub(super) period: Duration,
    pub(super) overrun: bool,
    pub(super) speedtest_active: bool,
    pub(super) scanning: HashSet<String>,
}

/// What the tick loop keeps per path between ticks.
pub(super) struct Paths {
    /// Per interface: the path classifier (it keeps the DNS memory and the scan tail of the path).
    /// Made once here, so a tick allocates no key.
    classifiers: HashMap<String, PathClassifier>,
    accs: HashMap<String, BucketAcc>,
    /// Interfaces that had carrier at least once in this run. A path that never had link
    /// (unused Ethernet port) takes no part in the verdict.
    had_link: HashMap<String, chrono::DateTime<chrono::Utc>>,
}

impl Paths {
    pub(super) fn new(ctx: &Ctx, now: chrono::DateTime<chrono::Utc>) -> Self {
        let classifiers = ctx.ifaces.iter().map(|(n, _)| (n.clone(), PathClassifier::new(ctx.cfg.classify.clone(), now))).collect();
        Self { classifiers, accs: HashMap::new(), had_link: HashMap::new() }
    }

    /// Classifies, shows and stores the samples of one tick. Returns the paths that take part
    /// in the verdict, and the class of the tick from their instant states (task 0343).
    pub(super) fn record(
        &mut self,
        ctx: &Ctx,
        hop: &mut IspHop,
        sum: &mut Summary,
        samples: Vec<Probed>,
        f: &TickFacts,
    ) -> (Vec<classify::VerdictPath>, TickClass) {
        let (mut states, mut class) = (Vec::new(), ClassOf::default());
        for Probed { mut s, dns_ans, .. } in samples {
            s.speedtest_active = f.speedtest_active;
            s.scan_active = f.scanning.contains(&s.iface);
            s.overrun = f.overrun;
            s.t = Some(f.at);
            check_dns_answers(ctx, &s.iface, dns_ans);
            let Some(c) = self.classifiers.get_mut(&s.iface) else { continue };
            let (inst, tr) = classify_sample(c, hop, &s, f.at);
            s.state = inst;
            if let Some(t) = &tr {
                ctx.emit(EventKind::StateChange { iface: s.iface.clone(), from: t.from, to: t.to, prev_duration_s: t.prev_duration_s });
            }
            let deb = c.state();
            sum.path_tick(&s, deb, tr.is_some(), f.period);
            if note_link(&mut self.had_link, &s.iface, s.role, s.link.carrier, f.at) {
                take_part(&mut states, &mut class, c, s.role, inst);
            }
            let acc = self.accs.entry(s.iface.clone()).or_default();
            let path = LivePath { inst, deb, since: c.since(), at: f.at, period: f.period };
            ctx.live.update(|snap| {
                if let Some(il) = snap.ifaces.get_mut(&s.iface) {
                    update_live_path(il, acc, &mut s, path);
                }
            });
            ctx.store.send(Record::Sample(s));
        }
        (states, class.class())
    }
}

/// Adds a path that takes part in the verdict (`note_link`): its debounced state and the evidence
/// of its episode, and its instant state for the class of the tick (task 0343). The live loop
/// and the `stall_tests` harness both call it.
pub(super) fn take_part(
    states: &mut Vec<classify::VerdictPath>,
    class: &mut ClassOf,
    c: &PathClassifier,
    role: IfaceRole,
    inst: PathState,
) {
    states.push(classify::VerdictPath { role, state: c.state(), gateway: c.gateway_evidence() });
    class.add(role, inst, c.own_activity());
}
