//! The proof gate of the urgent outage alert (task 0371, `docs/design/0371-stall-hold.md`
//! sections 3, 5 and 6). After a host stall the urgent alert goes only for a layer that the ticks
//! on time prove. The hold, the stall mark, the pins and the shown verdict do not change: the gate
//! only turns [`AlertGate::Network`] into [`AlertGate::Closed`].

use super::*;

/// The kind of a tick for the counts of the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// On time, class evidence.
    Evidence,
    /// Late ([`Late::host_late`]).
    Late,
    Other,
}

/// Evidence ticks and late ticks over some ticks.
#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    evidence: u32,
    late: u32,
}

impl Counts {
    fn add(&mut self, k: Kind) {
        match k {
            Kind::Evidence => self.evidence += 1,
            Kind::Late => self.late += 1,
            Kind::Other => {}
        }
    }

    fn remove(&mut self, k: Kind) {
        match k {
            Kind::Evidence => self.evidence -= 1,
            Kind::Late => self.late -= 1,
            Kind::Other => {}
        }
    }

    /// Evidence ticks outnumber late ticks.
    fn more_evidence(self) -> bool {
        self.evidence > self.late
    }
}

/// The kinds of the last `min_outage_s` ticks and their counts (`recent` of the spec). The ring
/// is made once, at its full size: no tick allocates. `alerts.min_outage_s` is read once when the
/// tick loop starts (`VerdictTrack::new`), so the size never changes while the ring lives. The
/// config limits it to 86 400 ticks (one byte each). One entry is one tick: with a probe interval
/// other than 1 s the window is `min_outage_s` ticks, not seconds.
struct Recent {
    ring: Vec<Kind>,
    next: usize,
    counts: Counts,
}

impl Recent {
    fn new(min_outage_s: u64) -> Self {
        let len = usize::try_from(min_outage_s).unwrap_or(usize::MAX).max(1);
        Self { ring: vec![Kind::Other; len], next: 0, counts: Counts::default() }
    }

    fn push(&mut self, k: Kind) {
        let old = std::mem::replace(&mut self.ring[self.next], k);
        self.counts.remove(old);
        self.counts.add(k);
        self.next = (self.next + 1) % self.ring.len();
    }
}

/// The failing run of the on-time verdict: its start and its counts since the start (`s` and
/// `run` of the spec).
#[derive(Clone, Copy, Debug)]
struct Run {
    since: chrono::DateTime<chrono::Utc>,
    counts: Counts,
}

/// The facts of the gate over the ticks so far (transition table, spec section 6).
pub(super) struct ProofGate {
    debounce: u32,
    min_outage_s: u64,
    /// A late tick came, and `debounce` good ticks on time in a row have not followed it yet
    /// (the stall flag: a tick is clean when it is not set).
    stalled: bool,
    good_in_row: u32,
    run: Option<Run>,
    recent: Recent,
    /// The verdict of the on-time states in the last tick.
    on_time: Verdict,
    /// The on-time ticks prove `on_time` in the last tick.
    proved: bool,
}

impl ProofGate {
    pub(super) fn new(debounce_ticks: u32, min_outage_s: u64) -> Self {
        Self {
            debounce: debounce_ticks,
            min_outage_s,
            stalled: false,
            good_in_row: 0,
            run: None,
            recent: Recent::new(min_outage_s),
            on_time: Verdict::Unknown,
            proved: false,
        }
    }

    /// One tick: its lateness, its class and the verdict of the on-time states after it
    /// (`on_time`: `classify::verdict_of` over the [`super::on_time::OnTimePath`] states).
    pub(super) fn step(&mut self, late: bool, class: TickClass, on_time: Verdict, at: chrono::DateTime<chrono::Utc>) {
        let kind = match (late, class) {
            (true, _) => Kind::Late,
            (false, TickClass::Evidence) => Kind::Evidence,
            _ => Kind::Other,
        };
        self.stall_flag(late, class);
        self.recent.push(kind);
        self.run = if LiveVerdict::new(on_time, false).failing() {
            let mut run = self.run.unwrap_or(Run { since: at, counts: Counts::default() });
            run.counts.add(kind);
            Some(run)
        } else {
            None
        };
        self.on_time = on_time;
        self.proved = self.run.is_some_and(|r| {
            let long = (at - r.since).num_seconds() >= self.min_outage_s as i64;
            long && (r.counts.more_evidence() || self.recent.counts.more_evidence())
        });
    }

    /// T1-T5: a late tick sets the flag; `debounce` good ticks on time in a row clear it.
    fn stall_flag(&mut self, late: bool, class: TickClass) {
        if late {
            self.stalled = true;
            self.good_in_row = 0;
        } else if class == TickClass::Good {
            self.good_in_row = self.good_in_row.saturating_add(1);
            self.stalled &= self.good_in_row < self.debounce;
        } else {
            self.good_in_row = 0;
        }
    }

    /// The gate of the last tick for the shown verdict `shown`: the base gate `base`
    /// ([`OverrunHold::alert_gate`]), except that a `Network` gate after a host stall needs the
    /// proof of the on-time ticks (`Proof(t, shown)`). Without it the gate is `Closed` (spec
    /// question 1). With no late tick since the last `debounce` good ticks the gate is the base
    /// gate, own ticks included (P2a).
    pub(super) fn gate(&self, base: AlertGate, shown: Verdict) -> AlertGate {
        let proved = self.proved && self.on_time == shown;
        if base == AlertGate::Network && self.stalled && !proved { AlertGate::Closed } else { base }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};

    const RP: Verdict = Verdict::RouterProblem;

    fn at(i: i64) -> DateTime<chrono::Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default() + Duration::seconds(i)
    }

    /// The gate only closes: a gate that the base closed or gave to the host stays as it is, and
    /// with no late tick the `Network` gate stays open whatever the on-time verdict says.
    #[test]
    fn the_gate_only_turns_network_into_closed() {
        let mut g = ProofGate::new(3, 10);
        g.step(false, TickClass::Evidence, Verdict::AllOk, at(0));
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Network, "no late tick: the base gate");
        g.step(true, TickClass::Evidence, RP, at(1));
        for base in [AlertGate::HostStalled, AlertGate::Closed] {
            assert_eq!(g.gate(base, RP), base, "{base:?}");
        }
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Closed, "after a stall, no proof");
    }

    /// The proof needs the on-time verdict to be the shown one, `min_outage_s` long, with more
    /// evidence ticks than late ticks since its start or in the last `min_outage_s` ticks.
    #[test]
    fn the_proof_needs_the_layer_the_time_and_the_count() {
        let mut g = ProofGate::new(3, 5);
        g.step(true, TickClass::Evidence, Verdict::AllOk, at(0));
        for i in 1..=5 {
            g.step(false, TickClass::Evidence, RP, at(i));
        }
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Closed, "4 s long: not long");
        g.step(false, TickClass::Evidence, RP, at(6));
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Network, "5 s long, 6 evidence ticks");
        assert_eq!(g.gate(AlertGate::Network, Verdict::WifiProblem), AlertGate::Closed, "another layer");
        // Six late ticks: the run has 6 against 6, the last 5 ticks are all late.
        for i in 7..=12 {
            g.step(true, TickClass::Evidence, RP, at(i));
        }
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Closed, "no majority");
        // Three good ticks on time clear the flag: the base gate again.
        for i in 13..=15 {
            g.step(false, TickClass::Good, Verdict::AllOk, at(i));
        }
        assert_eq!(g.gate(AlertGate::Network, RP), AlertGate::Network, "clean");
    }
}
