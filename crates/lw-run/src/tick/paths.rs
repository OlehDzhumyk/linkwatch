//! The per-path state of the tick loop: classifiers, minute buckets and the carrier memory.

use super::*;

/// The facts of one tick that every sample of the tick gets.
pub(super) struct TickFacts {
    pub(super) at: chrono::DateTime<chrono::Utc>,
    pub(super) period: Duration,
    pub(super) overrun: bool,
    /// The host was late in this tick ([`Late::host_late`]): the on-time view skips the tick.
    pub(super) host_late: bool,
    /// The interface that our speed test loads in this tick (task 0354).
    pub(super) speedtest_iface: Option<String>,
    pub(super) scanning: HashSet<String>,
}

impl TickFacts {
    /// Writes the facts of the tick into a sample of interface `s.iface`. Our speed test and our
    /// scan are own activity only on the interface they load (task 0354 for the speed test).
    pub(super) fn stamp(&self, s: &mut Sample) {
        s.speedtest_active = self.speedtest_iface.as_deref() == Some(s.iface.as_str());
        s.scan_active = self.scanning.contains(&s.iface);
        s.overrun = self.overrun;
        s.t = Some(self.at);
    }
}

/// What the tick loop keeps per path between ticks.
pub(super) struct Paths {
    /// Per interface: the path classifier (it keeps the DNS memory and the scan tail of the path).
    /// Made once here, so a tick allocates no key.
    classifiers: HashMap<String, PathClassifier>,
    /// Per interface: the debounced state over the ticks on time (task 0371).
    on_time: HashMap<String, OnTimePath>,
    /// The paths of the last tick that take part in the verdict, kept so a tick allocates no list.
    tick: TickPaths,
    accs: HashMap<String, BucketAcc>,
    /// Interfaces that had carrier at least once in this run. A path that never had link
    /// (unused Ethernet port) takes no part in the verdict.
    had_link: HashMap<String, chrono::DateTime<chrono::Utc>>,
}

impl Paths {
    pub(super) fn new(ctx: &Ctx, now: chrono::DateTime<chrono::Utc>) -> Self {
        let classifiers = ctx.ifaces.iter().map(|(n, _)| (n.clone(), PathClassifier::new(ctx.cfg.classify.clone(), now))).collect();
        let on_time = ctx.ifaces.iter().map(|(n, _)| (n.clone(), OnTimePath::new(ctx.cfg.classify.debounce_ticks))).collect();
        Self { classifiers, on_time, tick: TickPaths::default(), accs: HashMap::new(), had_link: HashMap::new() }
    }

    /// Classifies, shows and stores the samples of one tick. Returns the paths that take part
    /// in the verdict: their debounced and on-time states, and the class of the tick from their
    /// instant states (task 0343).
    pub(super) fn record(&mut self, ctx: &Ctx, hop: &mut IspHop, sum: &mut Summary, samples: Vec<Probed>, f: &TickFacts) -> &TickPaths {
        self.tick.clear();
        for Probed { mut s, dns_ans, .. } in samples {
            f.stamp(&mut s);
            check_dns_answers(ctx, &s.iface, dns_ans);
            let (Some(c), Some(on_time)) = (self.classifiers.get_mut(&s.iface), self.on_time.get_mut(&s.iface)) else { continue };
            let (inst, tr) = classify_sample(c, hop, &s, f.at);
            on_time.feed(inst, c.own_activity(), f.host_late);
            s.state = inst;
            if let Some(t) = &tr {
                ctx.emit(EventKind::StateChange { iface: s.iface.clone(), from: t.from, to: t.to, prev_duration_s: t.prev_duration_s });
            }
            let deb = c.state();
            sum.path_tick(&s, deb, tr.is_some(), f.period);
            if note_link(&mut self.had_link, &s.iface, s.role, s.link.carrier, f.at) {
                self.tick.take_part(c, on_time, s.role, inst);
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
        &self.tick
    }
}

/// The paths of one tick that take part in the verdict (`note_link`). The live loop and the test
/// harnesses (`stall_tests`, `stall_oracle`) fill it the same way ([`TickPaths::take_part`]).
#[derive(Default)]
pub(super) struct TickPaths {
    /// The debounced states and the evidence of each episode.
    states: Vec<classify::VerdictPath>,
    /// The on-time states ([`OnTimePath`]) with the same evidence (task 0371).
    on_time: Vec<classify::VerdictPath>,
    class: ClassOf,
}

impl TickPaths {
    pub(super) fn clear(&mut self) {
        self.states.clear();
        self.on_time.clear();
        self.class = ClassOf::default();
    }

    /// Adds a path: its debounced state and the evidence of its episode, its on-time state, and
    /// its instant state for the class of the tick (task 0343).
    pub(super) fn take_part(&mut self, c: &PathClassifier, on_time: &OnTimePath, role: IfaceRole, inst: PathState) {
        let gateway = c.gateway_evidence();
        self.states.push(classify::VerdictPath { role, state: c.state(), gateway });
        self.on_time.push(classify::VerdictPath { role, state: on_time.state(), gateway });
        self.class.add(role, inst, c.own_activity());
    }

    #[cfg(test)]
    pub(super) fn states(&self) -> &[classify::VerdictPath] {
        &self.states
    }

    /// The verdict of the debounced states ([`verdict_of_tick`]).
    pub(super) fn of_tick(&self, isp_known: bool) -> LiveVerdict {
        verdict_of_tick(&self.states, isp_known)
    }

    /// The verdict of the on-time states: what the ticks on time alone say (task 0371).
    pub(super) fn on_time(&self, isp_known: bool) -> Verdict {
        classify::verdict_of(&self.on_time, isp_known)
    }

    pub(super) fn class(&self) -> TickClass {
        self.class.class()
    }
}
