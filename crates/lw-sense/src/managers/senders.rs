//! Who sent a signal (task 0598). The match rules name the bus name of the source, and the bus
//! resolves it at each signal, also after an owner change. But the bus gives a signal that is sent
//! directly to our connection with no match rule, and zbus cannot check a well-known name. So
//! each user of the host could send a `StateChanged`. This check compares the unique name of the
//! sender, which only the bus writes, with the owner of the source name.
//!
//! | Sender | Signal |
//! |---|---|
//! | the bus, for an owner change | read; it names the old and the new owner |
//! | the last or the second last known owner | read: an old owner can have signals in the queue |
//! | another name | the bus is asked for the owner now; read when it is this name |
//! | refused before | dropped with no call, until the next owner change |
//! | another name, and the bus gave no answer in the last `OWNER_RETRY` | lost: it can be the owner; no call |
//! | the source has no owner, or no sender | dropped |

use super::limits::OWNER_RETRY;
use super::parse::{BUS, SOURCES, Signal, parse};
use crate::model::ManagerSource;
use std::time::Duration;
use zbus::Message;

/// Known owners of one source: the one now and the one before it (a restart of the program).
const OWNERS: usize = 2;
/// Refused senders kept. A sender that connects again to get a new name costs one call to the bus
/// each time; more names than this start the list again.
const REFUSED: usize = 16;

/// The unique names (`:1.5`) that own or owned a source name, and the refused ones.
#[derive(Debug, Default)]
pub(super) struct Senders {
    /// The newest is the last.
    owners: Vec<(ManagerSource, String)>,
    refused: Vec<(ManagerSource, String)>,
    /// The sources whose last owner lookup failed, and when (the time since the connection).
    failed: Vec<(ManagerSource, Duration)>,
}

/// What [`Senders::check`] says about a signal.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Check {
    Read,
    Drop,
    /// The bus does not say who owns the name of the source: the signal is not read, and counts.
    Lost(ManagerSource),
    /// The sender is not known: ask the bus for the owner of the source name, give the answer to
    /// [`Senders::answer`], then check the signal again.
    Ask(Unknown),
}

/// A sender that is not known to own the name of `source`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Unknown {
    source: ManagerSource,
    /// The bus name of the source.
    pub(super) name: &'static str,
    sender: String,
}

impl Senders {
    /// Whether `msg` is a signal of a source and its true sender sent it. `now`: the time since the
    /// connection.
    pub(super) fn check(&mut self, msg: &Message, now: Duration) -> Check {
        let header = msg.header();
        let (Some(signal), Some(sender)) = (parse(msg), header.sender()) else { return Check::Drop };
        let sender = sender.as_str();
        let source = match signal {
            Signal::Owner { source, .. } if sender == BUS => return self.owner_change(source, msg),
            Signal::Owner { .. } => return Check::Drop,
            Signal::Device { source, .. } => source,
        };
        let known = |list: &[(ManagerSource, String)]| list.iter().any(|(s, n)| *s == source && n == sender);
        if known(&self.owners) {
            return Check::Read;
        }
        let Some((_, name)) = SOURCES.iter().find(|(s, _)| *s == source).filter(|_| !known(&self.refused)) else {
            return Check::Drop;
        };
        if self.failed.iter().any(|(s, at)| *s == source && now.saturating_sub(*at) < OWNER_RETRY) {
            return Check::Lost(source);
        }
        Check::Ask(Unknown { source, name, sender: sender.to_string() })
    }

    /// The bus gave `owner` for the name of `who` (None: it has no owner), or no answer. The next
    /// check of the signal does not ask again.
    pub(super) fn answer(&mut self, who: Unknown, owner: anyhow::Result<Option<String>>, now: Duration) {
        if owner.as_ref().is_ok_and(|o| o.as_ref() != Some(&who.sender)) {
            tracing::debug!("a D-Bus signal for {} is not from its owner, dropped", who.name);
            if self.refused.len() >= REFUSED {
                self.refused.clear();
            }
            self.refused.push((who.source, who.sender));
        }
        self.asked(who.source, owner, now);
    }

    /// Keeps what the bus said about the owner of `source`.
    pub(super) fn asked(&mut self, source: ManagerSource, owner: anyhow::Result<Option<String>>, now: Duration) {
        self.failed.retain(|(s, _)| *s != source);
        match owner {
            Ok(Some(owner)) => self.learn(source, owner),
            Ok(None) => {}
            Err(e) => {
                tracing::debug!("the owner of the D-Bus name of {source:?} is not known: {e:#}");
                self.failed.push((source, now));
            }
        }
    }

    /// `NameOwnerChanged(name, old, new)`: an empty name is no owner.
    fn owner_change(&mut self, source: ManagerSource, msg: &Message) -> Check {
        let Ok((_, old, new)) = msg.body().deserialize::<(String, String, String)>() else { return Check::Drop };
        self.refused.clear();
        self.failed.retain(|(s, _)| *s != source);
        for owner in [old, new].into_iter().filter(|n| !n.is_empty()) {
            self.learn(source, owner);
        }
        Check::Read
    }

    fn learn(&mut self, source: ManagerSource, owner: String) {
        self.owners.retain(|(s, n)| (*s, n) != (source, &owner));
        self.owners.push((source, owner));
        if self.owners.iter().filter(|(s, _)| *s == source).count() > OWNERS
            && let Some(oldest) = self.owners.iter().position(|(s, _)| *s == source)
        {
            self.owners.remove(oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse::{NM, NM_DEVICE, WPA};
    use super::*;

    const NETWORK_MANAGER: ManagerSource = ManagerSource::NetworkManager;

    /// One signal on our connection, or a change of what the bus answers.
    enum Step {
        /// A device state change of NetworkManager from this unique name.
        Device(&'static str),
        /// An owner change of the bus name, from the sender: (sender, bus name, old, new).
        Owner(&'static str, &'static str, &'static str, &'static str),
        /// The bus gives this owner of NetworkManager from now on; None: no owner.
        Bus(Option<&'static str>),
        /// The bus does not answer from now on.
        Hangs,
        /// This time goes by.
        Wait(Duration),
    }

    /// What happens to `msg`, with this answer of the bus.
    fn read(senders: &mut Senders, msg: &Message, now: Duration, owner: impl FnOnce() -> anyhow::Result<Option<String>>) -> Check {
        match senders.check(msg, now) {
            Check::Ask(who) => {
                assert_eq!(who.name, NM);
                senders.answer(who, owner(), now);
                senders.check(msg, now)
            }
            known => known,
        }
    }

    /// What happens to each signal, and the count of the calls to the bus.
    fn run(steps: Vec<Step>) -> (Vec<Check>, u32) {
        let (mut senders, mut bus, mut calls, mut got) = (Senders::default(), Some(None), 0, Vec::new());
        let mut now = Duration::ZERO;
        for step in steps {
            let msg = match step {
                Step::Bus(owner) => {
                    bus = Some(owner);
                    continue;
                }
                Step::Hangs => {
                    bus = None;
                    continue;
                }
                Step::Wait(time) => {
                    now += time;
                    continue;
                }
                Step::Device(from) => {
                    let path = "/org/freedesktop/NetworkManager/Devices/3";
                    Message::signal(path, NM_DEVICE, "StateChanged").sender(from).build(&(30u32, 100u32, 38u32)).unwrap()
                }
                Step::Owner(from, name, old, new) => {
                    Message::signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged").sender(from).build(&(name, old, new)).unwrap()
                }
            };
            got.push(read(&mut senders, &msg, now, || {
                calls += 1;
                bus.map(|o| o.map(String::from)).ok_or_else(|| anyhow::anyhow!("no answer"))
            }));
        }
        (got, calls)
    }

    #[test]
    fn only_the_owner_of_the_bus_name_is_read() {
        use Step::*;
        let rows: [(&str, Vec<Step>, &[bool], u32); 8] = [
            ("the owner: one call", vec![Bus(Some(":1.5")), Device(":1.5"), Device(":1.5")], &[true, true], 1),
            ("another local user: one call", vec![Bus(Some(":1.5")), Device(":1.66"), Device(":1.66")], &[false, false], 1),
            (
                "another user beside the owner",
                vec![Bus(Some(":1.5")), Device(":1.5"), Device(":1.66"), Device(":1.5")],
                &[true, false, true],
                2,
            ),
            (
                "no owner, then the program starts",
                vec![Bus(None), Device(":1.9"), Owner(BUS, NM, "", ":1.9"), Device(":1.9")],
                &[false, true, true],
                1,
            ),
            (
                "a restart: the last signals of the old owner come after the change",
                vec![Bus(Some(":1.9")), Owner(BUS, NM, ":1.5", ""), Owner(BUS, NM, "", ":1.9"), Device(":1.5"), Device(":1.9")],
                &[true, true, true, true],
                0,
            ),
            ("a signal of the new owner comes before the change", vec![Bus(Some(":1.9")), Device(":1.9")], &[true], 1),
            (
                "another user cannot name an owner",
                vec![Bus(Some(":1.5")), Owner(":1.66", NM, ":1.5", ":1.66"), Device(":1.66")],
                &[false, false],
                1,
            ),
            (
                "the owner of another source is not the owner of this one",
                vec![Bus(Some(":1.5")), Owner(BUS, WPA, "", ":1.7"), Device(":1.7")],
                &[true, false],
                1,
            ),
        ];
        for (case, steps, read, calls) in rows {
            let want = read.iter().map(|r| if *r { Check::Read } else { Check::Drop }).collect();
            assert_eq!(run(steps), (want, calls), "{case}");
        }
    }

    /// A lookup that hangs holds the reader for 2 s: a flood of signals must not cost one each.
    #[test]
    fn without_an_answer_of_the_bus_signals_are_lost_with_one_call_for_each_pause() {
        use Check::{Drop, Lost, Read};
        use Step::*;
        const LOST: Check = Lost(NETWORK_MANAGER);
        let flood = |n| (0..n).map(|_| Device(":1.66"));
        let almost = OWNER_RETRY - Duration::from_millis(1);
        let rows: [(&str, Vec<Step>, Vec<Check>, u32); 5] = [
            ("a flood", [Hangs].into_iter().chain(flood(100)).collect(), (0..100).map(|_| LOST).collect(), 1),
            (
                "the bus answers again after the pause",
                vec![Hangs, Device(":1.5"), Bus(Some(":1.5")), Wait(almost), Device(":1.5"), Wait(OWNER_RETRY - almost), Device(":1.5")],
                vec![LOST, LOST, Read],
                2,
            ),
            (
                "the owner is known and another user is not",
                vec![Bus(Some(":1.5")), Device(":1.5"), Hangs, Device(":1.66"), Device(":1.5")],
                vec![Read, LOST, Read],
                2,
            ),
            (
                "a sender refused before is not the owner: not lost",
                vec![Bus(Some(":1.5")), Device(":1.66"), Hangs, Device(":1.77"), Device(":1.66")],
                vec![Drop, LOST, Drop],
                2,
            ),
            (
                "an owner change ends the pause",
                vec![Hangs, Device(":1.66"), Bus(Some(":1.9")), Owner(BUS, NM, "", ":1.9"), Device(":1.9"), Device(":1.66")],
                vec![LOST, Read, Read, Drop],
                2,
            ),
        ];
        for (case, steps, want, calls) in rows {
            assert_eq!(run(steps), (want, calls), "{case}");
        }
    }

    /// [`super::super::Reader::open`] asks for each owner before the first signal.
    #[test]
    fn an_owner_asked_at_the_start_costs_no_call_at_its_signal() {
        let now = Duration::ZERO;
        let msg = Message::signal("/a", NM_DEVICE, "StateChanged").sender(":1.5").build(&(30u32, 100u32, 38u32)).unwrap();
        for (owner, want) in
            [(Ok(Some(":1.5".to_string())), Check::Read), (Err(anyhow::anyhow!("no answer")), Check::Lost(NETWORK_MANAGER))]
        {
            let mut senders = Senders::default();
            senders.asked(NETWORK_MANAGER, owner, now);
            assert_eq!(senders.check(&msg, now), want);
        }
    }

    #[test]
    fn a_signal_without_a_sender_is_dropped() {
        let msg = Message::signal("/a", NM_DEVICE, "StateChanged").build(&(30u32, 100u32, 38u32)).unwrap();
        assert_eq!(Senders::default().check(&msg, Duration::ZERO), Check::Drop);
    }

    #[test]
    fn the_kept_names_are_bounded() {
        let (mut senders, now) = (Senders::default(), Duration::ZERO);
        for i in 0..100 {
            let names = (NM, format!(":1.{i}"), format!(":1.{}", i + 1));
            let change = Message::signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged").sender(BUS).build(&names).unwrap();
            assert_eq!(senders.check(&change, now), Check::Read);
        }
        assert_eq!(senders.owners.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), [":1.99", ":1.100"]);
        for i in 200..300 {
            let from = format!(":1.{i}");
            let msg = Message::signal("/a", NM_DEVICE, "StateChanged").sender(from.as_str()).build(&(30u32, 100u32, 38u32)).unwrap();
            assert_eq!(read(&mut senders, &msg, now, || Ok(Some(":1.100".into()))), Check::Drop);
        }
        assert!(senders.refused.len() <= REFUSED);
    }
}
