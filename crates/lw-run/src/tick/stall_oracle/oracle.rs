//! The oracle of the spec over one run: P1-P4 and the delay rule. It judges the output of a system
//! against the reference (the frozen base step) and the on-time view of each tick.

use super::base_step::BaseTick;
use super::head::{Sent, TickOut, WARM};
use super::shadow::OnTime;
use super::*;

/// A property of the oracle (spec "Oracle").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Prop {
    /// No urgent alert on a tick with the mark.
    P1,
    /// No late tick yet: the system shows, marks and sends what the base does.
    P2a,
    /// A clean tick: an urgent alert only where the base is ready.
    P2b,
    /// The observer rule: after a host stall, an urgent alert only for a layer that the on-time
    /// ticks prove.
    P3,
    /// The delay rule: the urgent alert comes by the bound.
    P4,
}

pub(super) const PROPS: [Prop; 5] = [Prop::P1, Prop::P2a, Prop::P2b, Prop::P3, Prop::P4];

/// One property broken at one tick (index after the warm-up).
#[derive(Clone, Debug)]
pub(super) struct Violation {
    pub(super) prop: Prop,
    pub(super) at: usize,
    pub(super) what: String,
}

/// The reference of one input, per tick (warm-up included).
pub(super) struct Reference {
    pub(super) base: Vec<BaseTick>,
    pub(super) facts: Vec<OnTime>,
    pub(super) late: Vec<bool>,
    pub(super) d: u32,
}

/// Every violation of the output `h` of a system.
pub(super) fn check(r: &Reference, h: &[TickOut]) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut late_seen = false;
    for (t, late) in r.late.iter().enumerate().skip(WARM) {
        late_seen |= *late;
        safety(r, h, t, late_seen, &mut out);
    }
    out.extend(liveness(r, h));
    out
}

fn short(o: TickOut) -> String {
    format!("{:?}{} {:?}", o.shown, if o.mark { "*" } else { "" }, o.alert)
}

/// P1, P2 and P3 at tick `t`; `late_seen`: a late tick came at `t` or before.
fn safety(r: &Reference, h: &[TickOut], t: usize, late_seen: bool, out: &mut Vec<Violation>) {
    let (o, b, f) = (h[t], r.base[t], &r.facts[t]);
    let urgent = o.alert == Sent::Urgent;
    let mut push = |prop, what: String| out.push(Violation { prop, at: t - WARM, what });
    if urgent && o.mark {
        push(Prop::P1, format!("urgent {:?} with the mark", o.shown));
    }
    if !late_seen && o != b.out {
        push(Prop::P2a, format!("{} vs base {}", short(o), short(b.out)));
    }
    if f.clean && urgent && !b.ready {
        push(Prop::P2b, format!("urgent {:?}, base not ready", o.shown));
    }
    if !f.clean && urgent && !f.proves(o.shown) {
        let why = format!("on time {:?} long {} run {} recent {}", f.shadow, f.long, f.run, f.recent);
        push(Prop::P3, format!("urgent {:?}; {why}", o.shown));
    }
}

/// P4 for the first tick `o` where the base is ready and the urgent alert is allowed (clean, or
/// proved). The bound is `o`, or `l + d` when the last late tick `l` before `o` is less than `d`
/// ticks before it. The urgent alert counts from the start of the failing run of the base (an
/// alert sent before a mark cleared is still open). No verdict when the input ends before the
/// bound or the base verdict stops failing before it.
fn liveness(r: &Reference, h: &[TickOut]) -> Option<Violation> {
    let allowed = |t: usize| r.base[t].ready && (r.facts[t].clean || r.facts[t].proves(r.base[t].out.shown));
    let o = (WARM..h.len()).find(|t| allowed(*t))?;
    let d = r.d as usize;
    let bound = match (WARM..o).rev().find(|l| r.late[*l]) {
        Some(l) if o - l < d => l + d,
        _ => o,
    };
    let failing = |t: usize| LiveVerdict::new(r.base[t].out.shown, false).failing();
    if bound >= h.len() || !(o..=bound).all(failing) {
        return None;
    }
    if (r.base[o].run_start.max(WARM)..=bound).any(|u| h[u].alert == Sent::Urgent) {
        return None;
    }
    let first = (bound..h.len()).find(|u| h[*u].alert == Sent::Urgent).map_or("none".to_string(), |u| (u - WARM).to_string());
    Some(Violation { prop: Prop::P4, at: o - WARM, what: format!("bound {}, first urgent {first}", bound - WARM) })
}
