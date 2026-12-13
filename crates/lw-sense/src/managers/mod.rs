//! Network manager signals on the D-Bus system bus (task 0426): NetworkManager device states and
//! reasons, the wpa_supplicant disconnect reason, the iwd station state and the systemd-networkd
//! link state. One connection, a match rule for each signal, and a bounded queue for each rule.
//!
//! Each method call has a timeout (`limits::CALL`). A queue that is full makes the bus reader of
//! zbus wait, so the caller must take the messages continuously ([`Reader::next`]).

mod parse;

pub use parse::{Code, SOURCES, Signal, networkd_index, parse};
pub use zbus::{Message, Variant};

use crate::model::{ManagerNotSeen, ManagerSource};
use anyhow::Context;
use futures::StreamExt;
use futures::stream::SelectAll;
use parse::*;
use std::num::NonZeroUsize;
use zbus::{Connection, MessageStream, OwnedVariant};

pub mod limits {
    use std::time::Duration;

    /// The time for the connection and its authentication: a bus that does not answer in this
    /// time is `no_bus`.
    pub const CONNECT: Duration = Duration::from_secs(5);
    /// The time for each method call (a `Get`, a `Ping`, an `AddMatch`): a call that hangs must
    /// not stop the reader for longer.
    pub const CALL: Duration = Duration::from_secs(2);
    /// The messages that each match rule queues. A state flip sends one signal; NetworkManager
    /// sends about 5 for one connect.
    pub const QUEUE: usize = 64;
}

/// One connection to the system bus, with the match rules of the sources.
pub struct Reader {
    conn: Connection,
    streams: SelectAll<MessageStream>,
}

/// The match rules: the device signals of each source, and the owner changes of their names.
fn rules() -> Vec<String> {
    let props = |arg0: &str| format!("type='signal',interface='{PROPERTIES}',member='PropertiesChanged',arg0='{arg0}'");
    let mut out = vec![
        format!("type='signal',interface='{NM_DEVICE}',member='StateChanged'"),
        props(WPA_IFACE),
        props(IWD_STATION),
        props(NETWORKD_LINK),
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
        Ok(Self { conn, streams })
    }

    /// The next signal. None: the connection ended.
    pub async fn next(&mut self) -> Option<anyhow::Result<Message>> {
        Some(self.streams.next().await?.map_err(anyhow::Error::from))
    }

    /// Whether `source` can be read: its name has an owner, and the bus policy lets this user
    /// call it (a `Peer.Ping`; `AccessDenied` is the policy).
    pub async fn health(&self, source: ManagerSource) -> Result<(), ManagerNotSeen> {
        let name = SOURCES.iter().find(|(s, _)| *s == source).map_or(NM, |(_, n)| *n);
        let owned = self.call(BUS, "/org/freedesktop/DBus", BUS, "NameHasOwner", &(name,)).await;
        match owned.and_then(|m| m.body().deserialize::<bool>().map_err(Into::into)) {
            Ok(true) => {}
            Ok(false) => return Err(ManagerNotSeen::NotRunning),
            Err(_) => return Err(ManagerNotSeen::NoBus),
        }
        match self.call(name, "/", "org.freedesktop.DBus.Peer", "Ping", &()).await {
            Err(e) if denied(&e) => Err(ManagerNotSeen::Permission),
            // Another error (for example an unknown method) is an answer: the policy let it pass.
            _ => Ok(()),
        }
    }

    /// The interface name of the device at `path`. None: the source does not know it now.
    pub async fn device_name(&self, source: ManagerSource, path: &str) -> anyhow::Result<Option<String>> {
        let (name, iface, prop) = match source {
            ManagerSource::NetworkManager => (NM, NM_DEVICE, "Interface"),
            ManagerSource::WpaSupplicant => (WPA, WPA_IFACE, "Ifname"),
            ManagerSource::Iwd => (IWD, IWD_DEVICE, "Name"),
            ManagerSource::Networkd => {
                let Some(index) = networkd_index(path) else { return Ok(None) };
                return Ok(nix::net::if_::if_indextoname(index).ok().and_then(|c| c.into_string().ok()));
            }
            ManagerSource::Other => return Ok(None),
        };
        let reply = self.call(name, path, PROPERTIES, "Get", &(iface, prop)).await?;
        let value = reply.body().deserialize::<OwnedVariant>()?;
        Ok(String::try_from(value).ok().filter(|s| !s.is_empty()))
    }

    async fn call<B>(&self, dest: &str, path: &str, iface: &str, method: &str, body: &B) -> anyhow::Result<Message>
    where
        B: serde::Serialize + zbus::DynamicType,
    {
        // The connection has the same timeout (`method_timeout`); this one also bounds the send.
        let call = self.conn.call_method(Some(dest), path, Some(iface), method, body);
        Ok(tokio::time::timeout(limits::CALL, call).await.context("D-Bus call: no answer")??)
    }
}

/// The bus refused the call by its policy.
fn denied(e: &anyhow::Error) -> bool {
    match e.downcast_ref::<zbus::Error>() {
        Some(zbus::Error::FDO(f)) => matches!(**f, zbus::fdo::Error::AccessDenied(_)),
        Some(zbus::Error::MethodError(name, ..)) => name.as_str() == "org.freedesktop.DBus.Error.AccessDenied",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_rule_parses_and_names_one_signal() {
        let rules = rules();
        assert_eq!(rules.len(), 8);
        for r in &rules {
            zbus::MatchRule::try_from(r.as_str()).unwrap();
            assert!(r.contains("member="), "{r}: one member, not every signal of the bus");
        }
    }
}
