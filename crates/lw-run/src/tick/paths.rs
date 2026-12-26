//! The per-path state of the tick loop: classifiers, minute buckets and the carrier memory.

use super::*;
use crate::config::Classify;

/// The facts of one tick that every sample of the tick gets.
pub(super) struct TickFacts {
    /// The start of the tick; `now.at` is the time that the samples carry.
    pub(super) now: Moment,
    pub(super) period: Duration,
    pub(super) overrun: bool,
    /// The host was late in this tick ([`Late::host_late`]): the on-time view skips the tick.
    pub(super) host_late: bool,
    /// The interface that our speed test loads in this tick (task 0354).
    pub(super) speedtest_iface: Option<String>,
    pub(super) scanning: HashSet<String>,
    /// Every scan of the tick that the nl80211 listener saw (task 0220, H6).
    pub(super) scans: crate::scan_watch::TickScans,
}

impl TickFacts {
    /// Writes the facts of the tick into a sample of interface `s.iface`. Our speed test and a
    /// scan are own activity only on the interface they load (task 0354 for the speed test). A
    /// scan by another program is a scan too (task 0220), but only while the path has link: on
    /// a lost link the supplicant rescans to reconnect, a result of the outage, not its cause
    /// (review 0220-i2 r1 f1). Our own scan counts always. `scan_external` is the fact either
    /// way; it is unknown when the listener does not know the interface, and just after the listener
    /// opened, also in a scan of ours that it heard (task 0841).
    pub(super) fn stamp(&self, s: &mut Sample) {
        s.speedtest_active = self.speedtest_iface.as_deref() == Some(s.iface.as_str());
        let heard = self.scans.of(&s.iface);
        let ours = self.scanning.contains(&s.iface) || self.scans.ours(&s.iface);
        let linked = match &s.link {
            Some(l) => l.present && l.up && l.carrier,
            // Nobody read the link: only an answer from the internet says that the path had it.
            None => classify::carrier_of(s) == Some(true),
        };
        s.scan_active = ours || (linked && heard.flatten() == Some(true));
        s.scan_external = heard.map(|scan| scan == Some(true));
        s.overrun = self.overrun;
        s.t = Some(self.now.at);
    }
}

/// What the tick loop keeps per path between ticks.
pub(super) struct Paths {
    set: PathSet,
    accs: HashMap<String, BucketAcc>,
}

impl Paths {
    pub(super) fn new(ctx: &Ctx, now: Moment) -> Self {
        let ifaces = ctx.ifaces.get();
        let set = PathSet::for_intervals(&ctx.cfg.classify, &ctx.cfg.intervals, ifaces.iter().map(|(n, _)| n.as_str()), now);
        Self { set, accs: HashMap::new() }
    }

    /// The set of the paths, for the tests of its wiring.
    #[cfg(test)]
    pub(super) fn set_mut(&mut self) -> &mut PathSet {
        &mut self.set
    }

    /// Adopts the paths of `ifaces` that are new in the run (task 0434: the list only grows): a
    /// classifier from `now`, and a live row when the session has none.
    pub(super) fn adopt(&mut self, ctx: &Ctx, ifaces: &[(String, IfaceRole)], now: Moment) {
        if ifaces.len() == self.set.paths.len() {
            return;
        }
        for (name, role) in ifaces {
            if self.set.add(&ctx.cfg.classify, name, now) {
                ctx.live.update(|s| {
                    s.ifaces.entry(name.clone()).or_insert_with(|| IfaceLive {
                        name: name.clone(),
                        role: Some(*role),
                        ..Default::default()
                    });
                });
            }
        }
    }

    /// Classifies, shows and stores the samples of one tick. Returns the paths that take part
    /// in the verdict: their debounced and on-time states, and the class of the tick from their
    /// instant states (task 0343).
    pub(super) fn record(&mut self, ctx: &Ctx, hop: &mut IspHop, sum: &mut Summary, samples: Vec<Probed>, f: &TickFacts) -> &TickPaths {
        self.set.begin_tick();
        for Probed { mut s, dns_ans, .. } in samples {
            f.stamp(&mut s);
            check_dns_answers(ctx, &s.iface, dns_ans);
            let Some(fed) = self.set.feed(hop, &mut s, f.host_late, f.now) else { continue };
            if let Some(t) = &fed.transition {
                ctx.emit(EventKind::StateChange { iface: s.iface.clone(), from: t.from, to: t.to, prev_duration_s: t.prev_duration_s });
            }
            sum.path_tick(&s, fed.debounced, fed.transition.is_some(), f.now, f.period);
            let acc = self.accs.entry(s.iface.clone()).or_default();
            let path = LivePath { inst: fed.inst, deb: fed.debounced, since: fed.since, at: f.now.at, period: f.period };
            ctx.live.update(|snap| {
                if let Some(il) = snap.ifaces.get_mut(&s.iface) {
                    update_live_path(il, acc, &mut s, path);
                }
            });
            ctx.store.send(Record::Sample(s));
        }
        self.set.tick()
    }

    /// The classify state of the paths, read only (the open run reads it, task 0402).
    pub(super) fn classifiers(&self) -> &PathSet {
        &self.set
    }
}

/// The classify state of the paths of a run. [`PathSet::feed`] is the one per-tick step of a
/// path: the tick loop and the test harnesses (`stall_tests`, `stall_oracle`, `summary`,
/// `speedtest_tests`, `verdict_input_tests`, `local_error_tests`) call it.
pub(crate) struct PathSet {
    /// Per interface: what the ticks before left ([`Path`]). Made once, so a tick allocates no key.
    paths: HashMap<String, Path>,
    /// The paths of the last tick that take part in the verdict, kept so a tick allocates no list.
    tick: TickPaths,
    /// The hold of mid-run `Unknown` ticks of each new path (`classify::Debounce`, task 0503).
    unknown_hold: u32,
}

/// What the set keeps of one path between ticks.
struct Path {
    /// It keeps the DNS memory and the scan tail of the path too.
    classifier: PathClassifier,
    /// The debounced state over the ticks on time (task 0371).
    on_time: OnTimePath,
    /// A path that never had link in this run (unused Ethernet port) takes no part in the verdict.
    member: classify::VerdictMember,
    /// Its place in [`TickPaths`] in this tick; `None`: it takes no part (so far).
    place: Option<usize>,
}

/// What one sample of a path gave ([`PathSet::feed`]).
pub(crate) struct Fed {
    /// The state of this tick alone.
    pub(crate) inst: PathState,
    /// The change of the debounced state, if this tick made one.
    pub(crate) transition: Option<classify::Transition>,
    /// The debounced state after this tick, and since when it holds.
    pub(crate) debounced: PathState,
    pub(crate) since: chrono::DateTime<chrono::Utc>,
    /// Our own activity ran on the path ([`PathClassifier::own_activity`]).
    #[cfg(test)]
    pub(crate) own: bool,
}

impl PathSet {
    /// A set with the minimum hold of mid-run `Unknown` ticks (the test harnesses).
    #[cfg(test)]
    pub(crate) fn new<'a>(cfg: &Classify, ifaces: impl Iterator<Item = &'a str>, now: impl Into<Moment>) -> Self {
        Self::with_unknown_hold(cfg, ifaces, now.into(), classify::limits::MIN_UNKNOWN_HOLD_TICKS)
    }

    /// The set of the live run: the hold of mid-run `Unknown` ticks comes from the TCP period and
    /// the probe interval of `iv` (`classify::limits::unknown_hold_ticks`, task 0503).
    pub(crate) fn for_intervals<'a>(
        cfg: &Classify,
        iv: &crate::config::Intervals,
        ifaces: impl Iterator<Item = &'a str>,
        now: Moment,
    ) -> Self {
        Self::with_unknown_hold(cfg, ifaces, now, classify::limits::unknown_hold_ticks(iv.tcp_s, iv.probe_ms))
    }

    /// The same, with a hold of `unknown_hold` mid-run `Unknown` ticks for every path
    /// (`classify::limits::unknown_hold_ticks`: from the TCP period).
    fn with_unknown_hold<'a>(cfg: &Classify, ifaces: impl Iterator<Item = &'a str>, now: Moment, unknown_hold: u32) -> Self {
        let mut set = Self { paths: HashMap::new(), tick: TickPaths::default(), unknown_hold };
        for n in ifaces {
            set.add(cfg, n, now);
        }
        set
    }

    /// Adds the path `iface` with a classifier from `now`. False: it is a path already.
    pub(crate) fn add(&mut self, cfg: &Classify, iface: &str, now: Moment) -> bool {
        if self.paths.contains_key(iface) {
            return false;
        }
        let classifier = PathClassifier::new(cfg.clone(), now).with_unknown_hold(self.unknown_hold);
        let on_time = OnTimePath::new(cfg.debounce_ticks, self.unknown_hold);
        self.paths.insert(iface.to_string(), Path { classifier, on_time, member: Default::default(), place: None });
        true
    }

    /// Starts a tick: no path takes part yet. A path without a sample in the tick takes no part.
    pub(crate) fn begin_tick(&mut self) {
        self.tick.clear();
        self.paths.values_mut().for_each(|p| p.place = None);
    }

    /// One sample of a path in this tick: classifies it, writes the instant state into `s`, feeds
    /// the on-time state and, if the path takes part in the verdict ([`classify::VerdictMember`]), adds it to
    /// the tick. `None`: `s.iface` is no path of the run.
    pub(crate) fn feed(&mut self, hop: &mut IspHop, s: &mut Sample, host_late: bool, now: impl Into<Moment>) -> Option<Fed> {
        let now = now.into();
        let c = &mut self.paths.get_mut(&s.iface)?.classifier;
        let (inst, transition) = classify_sample(c, hop, s, now);
        let note = c.evidence_mut().tick_note();
        // After a good tick the note is an old one: its time is not this tick, so it changes nothing.
        if let Some(note) = note {
            self.share_tick(&s.iface, note);
        }
        let Path { classifier: c, on_time, member, place } = self.paths.get_mut(&s.iface)?;
        on_time.feed(inst, c.own_activity(), host_late);
        s.state = inst;
        if member.note(s.role, classify::carrier_of(s), now.at) {
            *place = Some(self.tick.take_part(c, on_time, s, inst));
        }
        Some(Fed {
            inst,
            transition,
            debounced: c.state(),
            since: c.since(),
            #[cfg(test)]
            own: c.own_activity(),
        })
    }

    /// A bad tick of the path `iface`: a router answer in it counts for the other failing paths of
    /// the tick behind the same router, and theirs for it (`classify::share_tick`, ADR 0027). The
    /// paths fed before in this tick get their new evidence.
    fn share_tick(&mut self, iface: &str, note: classify::TickNote) {
        classify::share_tick(iface, note, self.paths.iter_mut().map(|(n, p)| (n.as_str(), p.classifier.evidence_mut())));
        for p in self.paths.values() {
            if let Some(i) = p.place {
                self.tick.set_evidence(i, p.classifier.gateway_evidence());
            }
        }
    }

    pub(crate) fn tick(&self) -> &TickPaths {
        &self.tick
    }

    /// The classifier of the path `iface`; `None`: no path of the run.
    pub(crate) fn classifier(&self, iface: &str) -> Option<&PathClassifier> {
        self.paths.get(iface).map(|p| &p.classifier)
    }
}

/// The paths of one tick that take part in the verdict (`classify::VerdictMember`). Only [`PathSet`] fills it.
#[derive(Default)]
pub(crate) struct TickPaths {
    /// The debounced states and the evidence of each episode.
    states: Vec<classify::VerdictPath>,
    /// The on-time states ([`OnTimePath`]) with the same evidence (task 0371).
    on_time: Vec<classify::VerdictPath>,
    class: ClassOf,
}

impl TickPaths {
    fn clear(&mut self) {
        self.states.clear();
        self.on_time.clear();
        self.class = ClassOf::default();
    }

    /// Adds a path: its debounced state and the evidence of its episode, its on-time state, and
    /// its instant state for the class of the tick (task 0343). The debounced states can come from the
    /// ticks before, so the path also says if this tick was blind. Returns the place of the path.
    fn take_part(&mut self, c: &PathClassifier, on_time: &OnTimePath, s: &Sample, inst: PathState) -> usize {
        let (gateway, blind) = (c.gateway_evidence(), classify::is_blind(s));
        let path = |state| classify::VerdictPath { role: s.role, state, gateway, blind };
        self.states.push(path(c.state()));
        self.on_time.push(path(on_time.state()));
        self.class.add(s.role, inst, c.own_activity());
        self.states.len() - 1
    }

    /// The evidence of the path at `place` after another path of the tick was fed.
    fn set_evidence(&mut self, place: usize, gateway: classify::GatewayEvidence) {
        for paths in [&mut self.states, &mut self.on_time] {
            paths[place].gateway = gateway;
        }
    }

    #[cfg(test)]
    pub(super) fn states(&self) -> &[classify::VerdictPath] {
        &self.states
    }

    /// The verdict of the debounced states ([`verdict_of_tick`]).
    pub(crate) fn of_tick(&self, isp_known: bool) -> LiveVerdict {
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
