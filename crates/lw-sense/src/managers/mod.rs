//! Network manager signals on the D-Bus system bus (task 0426): NetworkManager device states and
//! reasons, the wpa_supplicant disconnect reason, status codes and roam time, the iwd station state and the systemd-networkd
//! link state. One connection, a match rule for each signal, and a bounded queue for each rule.
//!
//! Each method call has a timeout (`limits::CALL`). A queue that is full makes the bus reader of
//! zbus wait, so the caller must take the messages continuously ([`Reader::next`]). A flood of
//! signals before the first answer about the owner of a name does this: the lookup holds the reader
//! for at most `limits::CALL`, and the signals wait in the queues and in the bus.
//!
//! Each match rule names its sender, and `senders` checks the sender of each signal again: a signal
//! of another local user is not read.

mod parse;
mod senders;

pub use parse::{Code, SOURCES, Signal, networkd_index, parse};
pub use zbus::{Message, Variant};

use crate::model::{ManagerNotSeen, ManagerSource};
use anyhow::Context;
use futures::StreamExt;
use futures::stream::SelectAll;
use parse::*;
use senders::{Check, Senders};
use std::num::NonZeroUsize;
use std::time::Instant;
use zbus::{Connection, MessageStream, OwnedVariant};

pub mod limits {
    use std::time::Duration;

    /// The time for the connection and its authentication: a bus that does not answer in this
    /// time is `no_bus`.
    pub const CONNECT: Duration = Duration::from_secs(5);
    /// The time for each method call (a `Get`, a `Ping`, an `AddMatch`): a call that hangs must
    /// not stop the reader for longer.
    pub const CALL: Duration = Duration::from_secs(2);
    /// The pause of the owner lookups of one source after one that failed. A lookup that hangs holds
    /// the reader for [`CALL`]: this is at most 2 s of each 12 s for one source, also in a flood of
    /// signals. It is short, because each signal of an unknown sender in the pause is lost.
    pub const OWNER_RETRY: Duration = Duration::from_secs(10);
    /// The messages that each match rule queues. A state flip sends one signal; NetworkManager
    /// sends about 5 for one connect.
    pub const QUEUE: usize = 64;
}

/// What [`Reader::next`] gives.
pub enum Received {
    /// A signal that the program behind a source sent.
    Signal(Message),
    /// A signal that is not read: the bus did not say in time who owns the name of this source.
    Lost(ManagerSource),
}

/// One connection to the system bus, with the match rules of the sources.
pub struct Reader {
    conn: Connection,
    streams: SelectAll<MessageStream>,
    senders: Senders,
    start: Instant,
    /// The signal whose sender is not checked yet: the caller can drop a [`Reader::next`] that waits
    /// for the bus, and the signal must not be lost with it.
    unchecked: Option<Message>,
}

/// The match rules: the device signals of each source, and the owner changes of their names. The
/// bus resolves a bus name in `sender` at each signal: a source can start or restart later.
fn rules() -> Vec<String> {
    let props = |sender: &str, arg0: &str| {
        format!("type='signal',sender='{sender}',interface='{PROPERTIES}',member='PropertiesChanged',arg0='{arg0}'")
    };
    let mut out = vec![
        format!("type='signal',sender='{NM}',interface='{NM_DEVICE}',member='StateChanged'"),
        props(WPA, WPA_IFACE),
        props(IWD, IWD_STATION),
        props(NETWORKD, NETWORKD_LINK),
    ];
    let owner = |name: &str| format!("type='signal',sender='{BUS}',interface='{BUS}',member='NameOwnerChanged',arg0='{name}'");
    out.extend(SOURCES.iter().map(|(_, name)| owner(name)));
    out
}

impl Reader {
    /// Connects to the system bus and adds the match rules. An error: the bus is not there or did
    /// not answer in time (`no_bus`).
    pub async fn open() -> anyhow::Result<Self> {
        if !cfg!(target_os = "linux") {
            anyhow::bail!("not Linux");
        }
        let build = zbus::connection::Builder::system().method_timeout(limits::CALL).build();
        let conn = tokio::time::timeout(limits::CONNECT, build).await.context("system bus: no answer")?.context("system bus")?;
        let mut streams = SelectAll::new();
        let queue = NonZeroUsize::new(limits::QUEUE);
        for rule in rules() {
            let add = MessageStream::for_match_rule(rule.as_str(), &conn, queue);
            let stream = tokio::time::timeout(limits::CALL, add).await.context("AddMatch: no answer")?.context("AddMatch")?;
            streams.push(stream);
        }
        // After the rules, so that no owner change is missed. A failed lookup is asked again later.
        let (mut senders, start) = (Senders::default(), Instant::now());
        for (source, name) in SOURCES {
            senders.asked(source, owner_of(&conn, name).await, start.elapsed());
        }
        Ok(Self { conn, streams, senders, start, unchecked: None })
    }

    /// The next signal of a source, or a lost one. None: the connection ended.
    pub async fn next(&mut self) -> Option<anyhow::Result<Received>> {
        loop {
            let msg = match self.unchecked.take() {
                Some(msg) => msg,
                None => match self.streams.next().await? {
                    Ok(msg) => msg,
                    Err(e) => return Some(Err(e.into())),
                },
            };
            match self.senders.check(&msg, self.start.elapsed()) {
                Check::Read => return Some(Ok(Received::Signal(msg))),
                Check::Lost(source) => return Some(Ok(Received::Lost(source))),
                Check::Drop => {}
                Check::Ask(who) => {
                    self.unchecked = Some(msg);
                    let owner = owner_of(&self.conn, who.name).await;
                    self.senders.answer(who, owner, self.start.elapsed());
                }
            }
        }
    }

    /// Whether `source` can be read: its name has an owner, and it answers this user ([`seen`]).
    pub async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        let name = SOURCES.iter().find(|(s, _)| *s == source).map_or(NM, |(_, n)| *n);
        let owned = call(&self.conn, BUS, "/org/freedesktop/DBus", BUS, "NameHasOwner", &(name,)).await;
        match owned.and_then(|m| m.body().deserialize::<bool>().map_err(Into::into)) {
            Ok(true) => {}
            Ok(false) => return Err(ManagerNotSeen::NotRunning),
            Err(_) => return Err(ManagerNotSeen::NoBus),
        }
        let ping = reply(&call(&self.conn, name, "/", "org.freedesktop.DBus.Peer", "Ping", &()).await);
        let get = match root_property(source).filter(|_| ping == Reply::Denied) {
            Some((path, iface, prop)) => reply(&call(&self.conn, name, path, PROPERTIES, "Get", &(iface, prop)).await),
            None => Reply::Denied,
        };
        seen(ping, get)
    }

    /// The interface name of the device at `path`. None: the source does not know it now. The call does not borrow
    /// the reader, so the caller can take signals during it.
    pub fn device_name(&self, source: ManagerSource, path: &str) -> impl Future<Output = anyhow::Result<Option<String>>> + use<> {
        let (conn, path) = (self.conn.clone(), path.to_string());
        async move {
            let (name, iface, prop) = match source {
                ManagerSource::NetworkManager => (NM, NM_DEVICE, "Interface"),
                ManagerSource::WpaSupplicant => (WPA, WPA_IFACE, "Ifname"),
                ManagerSource::Iwd => (IWD, IWD_DEVICE, "Name"),
                ManagerSource::Networkd => {
                    let Some(index) = networkd_index(&path) else { return Ok(None) };
                    return Ok(crate::link::name_of(index));
                }
                ManagerSource::Other => return Ok(None),
            };
            let reply = call(&conn, name, &path, PROPERTIES, "Get", &(iface, prop)).await?;
            let value = reply.body().deserialize::<OwnedVariant>()?;
            Ok(String::try_from(value).ok().filter(|s| !s.is_empty()))
        }
    }
}

async fn call<B>(conn: &Connection, dest: &str, path: &str, iface: &str, method: &str, body: &B) -> anyhow::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    // The connection has the same timeout (`method_timeout`); this one also bounds the send.
    let call = conn.call_method(Some(dest), path, Some(iface), method, body);
    Ok(tokio::time::timeout(limits::CALL, call).await.context("D-Bus call: no answer")??)
}

/// The unique name that owns the bus name `name` now. None: nobody.
async fn owner_of(conn: &Connection, name: &str) -> anyhow::Result<Option<String>> {
    match call(conn, BUS, "/org/freedesktop/DBus", BUS, "GetNameOwner", &(name,)).await {
        Ok(reply) => Ok(Some(reply.body().deserialize::<String>()?)),
        Err(e) if matches!(fdo(&e), Some(zbus::fdo::Error::NameHasNoOwner(_))) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The error reply behind `e`, when its name is one of the D-Bus specification.
fn fdo(e: &anyhow::Error) -> Option<&zbus::fdo::Error> {
    match e.downcast_ref::<zbus::Error>()? {
        zbus::Error::FDO(f) => Some(f),
        _ => None,
    }
}

/// What came back for a call to a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reply {
    Answer,
    /// The bus refused the call by its policy (`AccessDenied`).
    Denied,
    /// No answer in time, or another error.
    Failed,
}

fn reply<T>(call: &anyhow::Result<T>) -> Reply {
    match call {
        Ok(_) => Reply::Answer,
        Err(e) if matches!(fdo(e), Some(zbus::fdo::Error::AccessDenied(_))) => Reply::Denied,
        Err(_) => Reply::Failed,
    }
}

/// The health of a source that has an owner, from its reply to `Peer.Ping` and, when the policy
/// refuses the Ping, to a `Properties.Get` (`get`). Only an answer counts as seen (task 0598). The
/// policy of NetworkManager can refuse the Ping and allow the `Get`, the call that the name
/// lookup needs: a refused Ping alone is not "no permission".
fn seen(ping: Reply, get: Reply) -> Result<(), ManagerNotSeen> {
    match (ping, get) {
        (Reply::Answer, _) | (Reply::Denied, Reply::Answer) => Ok(()),
        (Reply::Denied, Reply::Denied) => Err(ManagerNotSeen::Permission),
        (Reply::Failed, _) | (Reply::Denied, Reply::Failed) => Err(ManagerNotSeen::Other),
    }
}

/// A property that the main object of a source always has: (path, interface, property). iwd has
/// none.
fn root_property(source: ManagerSource) -> Option<(&'static str, &'static str, &'static str)> {
    match source {
        ManagerSource::NetworkManager => Some(("/org/freedesktop/NetworkManager", NM, "Version")),
        ManagerSource::WpaSupplicant => Some(("/fi/w1/wpa_supplicant1", WPA, "Interfaces")),
        ManagerSource::Networkd => Some(("/org/freedesktop/network1", "org.freedesktop.network1.Manager", "OperationalState")),
        ManagerSource::Iwd | ManagerSource::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_rule_parses_and_names_one_signal() {
        let rules = rules();
        assert_eq!(rules.len(), 8);
        let senders = SOURCES.iter().map(|(_, name)| *name).chain([BUS; 4]);
        for (r, sender) in rules.iter().zip(senders) {
            zbus::MatchRule::try_from(r.as_str()).unwrap();
            assert!(r.contains("member="), "{r}: one member, not every signal of the bus");
            assert!(r.contains(&format!("sender='{sender}'")), "{r}: not a signal of any local user");
        }
    }

    /// Only an answer of the source counts as seen: not a timeout, and not another error reply.
    #[test]
    fn a_source_is_seen_only_when_it_answers() {
        /// The case, the reply to the Ping and to the Get, and the health.
        type Row = (&'static str, anyhow::Result<()>, anyhow::Result<()>, Result<(), ManagerNotSeen>);
        let refused = |e: zbus::fdo::Error| Err(anyhow::Error::from(zbus::Error::from(e)));
        let denied = || refused(zbus::fdo::Error::AccessDenied("policy".into()));
        let unknown = || refused(zbus::fdo::Error::UnknownMethod("Ping".into()));
        let no_answer = || Err(anyhow::anyhow!("D-Bus call: no answer"));
        let rows: [Row; 6] = [
            ("the Ping works", Ok(()), denied(), Ok(())),
            ("NetworkManager: the Ping is refused, the Get works", denied(), Ok(()), Ok(())),
            ("both are refused", denied(), denied(), Err(ManagerNotSeen::Permission)),
            ("the Ping is refused, no answer to the Get", denied(), no_answer(), Err(ManagerNotSeen::Other)),
            ("no answer to the Ping", no_answer(), denied(), Err(ManagerNotSeen::Other)),
            ("an error reply to the Ping", unknown(), denied(), Err(ManagerNotSeen::Other)),
        ];
        for (case, ping, get, want) in rows {
            assert_eq!(seen(reply(&ping), reply(&get)), want, "{case}");
        }
    }
}
