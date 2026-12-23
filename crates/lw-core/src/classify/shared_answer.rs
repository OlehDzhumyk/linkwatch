//! A router answer on one failing path counts for the other failing paths behind the same router
//! (task 0816, ADR 0027): a router that answers one path in a tick does not hang in this tick.
//!
//! The paths of one tick come one after the other, live and in the analyzer, and all have the time
//! of the tick. So each [`OutageEvidence`] keeps the note of its last counted bad tick, and
//! [`share_tick`] compares it with the notes of the other paths. A path that works in the tick, a
//! tick of our own activity and a late tick leave no note.

use super::OutageEvidence;
use crate::model::{IfaceRole, LinkState, PathState, PathTarget, TargetMatch, subnet_cidr};
use crate::target_network::same_target;
use chrono::{DateTime, Utc};
use std::net::Ipv4Addr;

/// What a sample says about the router of its path: the gateway address, and the address and the
/// prefix of the path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouterAddr {
    gateway: Ipv4Addr,
    own: Ipv4Addr,
    prefix: u8,
}

impl RouterAddr {
    /// `None`: the link was not read, or one of the values is not known.
    pub fn of(link: Option<&LinkState>) -> Option<Self> {
        let l = link?;
        Some(Self { gateway: l.gateway?, own: l.ipv4?, prefix: l.prefix_len? })
    }

    /// The same gateway address and the same subnet, by the one rule of "the same network"
    /// ([`same_target`], step 3). A sample has no MAC of the gateway: two routers with the same
    /// private address and subnet look the same (ADR 0027).
    fn is_same(self, other: Self) -> bool {
        matches!(same_target(&self.target(), &other.target()), TargetMatch::Same(_))
    }

    fn target(self) -> PathTarget {
        PathTarget {
            iface: String::new(),
            role: IfaceRole::Other,
            gateway_ip: Some(self.gateway.into()),
            gateway_mac: None,
            subnet: Some(subnet_cidr(self.own.into(), self.prefix)),
            ssid: None,
        }
    }
}

/// The router answer of one counted bad tick of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// The router answered on this path, and the path failed beyond it.
    Here,
    /// No answer that counts for another path, and none that this path needs.
    Closed,
    /// The router did not answer on this path.
    Silent,
}

/// The last counted bad tick of a path, for the other paths of the same tick.
#[derive(Debug, Clone, Copy)]
pub struct TickNote {
    at: DateTime<Utc>,
    router: Option<RouterAddr>,
    answer: Answer,
}

impl TickNote {
    /// The note of a counted bad tick in `state`. An answer counts for others only when the path
    /// failed at the ISP hop or beyond: with `dns_down` the internet answered.
    pub(super) fn new(at: DateTime<Utc>, state: PathState, answered: bool, router: Option<RouterAddr>) -> Self {
        let answer = match state {
            _ if !answered => Answer::Silent,
            PathState::IspDown | PathState::WanDown => Answer::Here,
            _ => Answer::Closed,
        };
        Self { at, router, answer }
    }

    /// `self` has the router answer that the silent tick `silent` of another path needs.
    pub(super) fn answers(&self, silent: &TickNote) -> bool {
        self.answer == Answer::Here
            && silent.answer == Answer::Silent
            && self.at == silent.at
            && self.router.zip(silent.router).is_some_and(|(a, b)| a.is_same(b))
    }

    /// The silent tick has its answer from another path: a second one does not count again.
    pub(super) fn close(&mut self) {
        self.answer = Answer::Closed;
    }
}

/// Shares the last tick of path `key` with the other paths. `paths` gives each path (its key and its
/// evidence) once. Call it after each counted bad tick of a path, live and in the analyzer.
pub fn share_tick<'a, K: PartialEq + ?Sized + 'a>(key: &K, note: TickNote, paths: impl Iterator<Item = (&'a K, &'a mut OutageEvidence)>) {
    let (mut mine, mut answer) = (None, None);
    for (k, e) in paths {
        if k == key {
            mine = Some(e);
            continue;
        }
        answer = answer.or(e.tick_note().filter(|n| n.answers(&note)));
        e.hear(&note);
    }
    if let (Some(e), Some(n)) = (mine, answer) {
        e.hear(&n);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{EvidenceTick, HopTick};
    use super::*;

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

    fn addr(gateway: u8, own: u8, prefix: u8) -> Option<RouterAddr> {
        Some(RouterAddr { gateway: Ipv4Addr::new(192, 0, 2, gateway), own: Ipv4Addr::new(192, 0, 2, own), prefix })
    }

    /// The silent ticks of path 0 that the answer of path 1 fills, for both orders of the paths.
    fn filled(silent: EvidenceTick, other: EvidenceTick) -> u32 {
        let run = |order: [usize; 2]| {
            let mut paths = [OutageEvidence::new(3), OutageEvidence::new(3)];
            for p in order {
                paths[p].add([silent, other][p]);
                if let Some(note) = paths[p].tick_note() {
                    share_tick(&p, note, [0, 1].iter().zip(paths.iter_mut()));
                }
            }
            assert_eq!(paths[1].gateway().filled, 0, "an answer needs no other one");
            paths[0].gateway().filled
        };
        let (a, b) = (run([0, 1]), run([1, 0]));
        assert_eq!(a, b, "the order of the paths changes nothing");
        a
    }

    #[test]
    fn an_answer_counts_only_for_the_same_tick_and_the_same_known_router() {
        use PathState::{DnsDown, IspDown, LanDown, Ok, WanDown};
        let silent =
            EvidenceTick { at: at(0), state: LanDown, answered: false, hop: HopTick::Silent, discounted: false, router: addr(1, 20, 24) };
        let answer = EvidenceTick { state: IspDown, answered: true, router: addr(1, 30, 24), ..silent };
        let rows = [
            ("the line, the same router", silent, answer, 1),
            ("the internet, the same router", silent, EvidenceTick { state: WanDown, ..answer }, 1),
            ("no answer", silent, EvidenceTick { answered: false, ..answer }, 0),
            ("another tick", silent, EvidenceTick { at: at(1), ..answer }, 0),
            ("another gateway", silent, EvidenceTick { router: addr(2, 30, 24), ..answer }, 0),
            ("another subnet with the same gateway", silent, EvidenceTick { router: addr(1, 30, 25), ..answer }, 0),
            ("the router of the answer is not known", silent, EvidenceTick { router: None, ..answer }, 0),
            ("no router is known", EvidenceTick { router: None, ..silent }, EvidenceTick { router: None, ..answer }, 0),
            ("the other path works", silent, EvidenceTick { state: Ok, ..answer }, 0),
            ("the internet answers on the other path", silent, EvidenceTick { state: DnsDown, ..answer }, 0),
            ("our own activity on the other path", silent, EvidenceTick { discounted: true, ..answer }, 0),
            ("our own activity on the silent path", EvidenceTick { discounted: true, ..silent }, answer, 0),
        ];
        for (case, a, b, want) in rows {
            assert_eq!(filled(a, b), want, "{case}");
        }
    }

    /// Two answers in one tick fill it once, and a filled tick is no answer for a third path.
    #[test]
    fn a_silent_tick_is_filled_once_and_passes_nothing_on() {
        let tick = |answered, router| EvidenceTick {
            at: at(0),
            state: PathState::IspDown,
            answered,
            hop: HopTick::Silent,
            discounted: false,
            router,
        };
        let feed = |ticks: [EvidenceTick; 3]| {
            let mut paths = [(); 3].map(|()| OutageEvidence::new(3));
            for (p, t) in ticks.into_iter().enumerate() {
                paths[p].add(t);
                let note = paths[p].tick_note().unwrap();
                share_tick(&p, note, [0, 1, 2].iter().zip(paths.iter_mut()));
            }
            paths.map(|e| e.gateway().filled)
        };
        let (here, other) = (addr(1, 20, 24), addr(9, 20, 24));
        assert_eq!(feed([tick(false, here), tick(true, here), tick(true, here)]), [1, 0, 0]);
        assert_eq!(feed([tick(false, here), tick(true, here), tick(false, other)]), [1, 0, 0]);
        assert_eq!(feed([tick(false, here), tick(false, here), tick(true, here)]), [1, 1, 0]);
    }
}
