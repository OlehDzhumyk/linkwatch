//! What "make this network your home" would save now, and why a path cannot be a part of it (task
//! 0571, docs/design/home-mode.md §6 "Set up"). This is stricter than the state of a path: a Wi-Fi whose
//! security is not known stays `home` there (H4) and is refused here.

use super::{HomeState, HomeView};
use crate::model::{HomePath, HomeRecord, IfaceRole, MAX_HOME_SSIDS, mac_octets};
use serde::Serialize;

/// Why a path is not a part of the confirmation. The first four are also the causes of
/// [`HomeState::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "HomeBlocker"))]
pub enum Blocker {
    /// The last read of the network is too old, or from the future.
    OldFacts,
    /// No carrier or no IPv4 address.
    NotConnected,
    /// The neighbour entry of the router is a permanent one: it proves no router.
    PermanentRouter,
    /// The kernel has no MAC address of the router now.
    RouterUnknown,
    /// Not a cable and not a Wi-Fi path.
    OtherKind,
    /// The name of the Wi-Fi is hidden, or not known now.
    NameUnknown,
    /// `Open`, `OWE` or `WEP`.
    NoPassword,
    /// The last scan does not say if the Wi-Fi has a password.
    SecurityUnknown,
    /// The path has another router than the one that is offered.
    OtherRouter,
}

/// What the confirmation changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "HomeChange"))]
pub enum Change {
    /// Home mode is off now.
    First,
    /// The same router; a Wi-Fi name can be new.
    Same,
    /// A saved Wi-Fi with another router: a new router, or a copy of the network.
    NewRouter,
    /// Neither the router nor a Wi-Fi of the saved home.
    OtherNetwork,
}

/// The network that a confirmation saves.
#[derive(Clone, PartialEq, Eq)]
pub struct Offer {
    pub change: Change,
    pub gateway_mac: String,
    /// The Wi-Fi names that the record will have: those of now, then the saved ones of this home.
    pub ssids: Vec<String>,
    /// The networks of now: the name of each Wi-Fi path with this router, None for a cable.
    pub seen: Vec<Option<String>>,
}

impl Offer {
    /// `old` with this network as the home. "Everyone" is off after it.
    #[must_use]
    pub fn record(&self, old: &HomeRecord, day: String) -> HomeRecord {
        old.turned_on(self.gateway_mac.clone(), self.ssids.clone(), day)
    }
}

/// The offer of now, and the reason of each path that has no part in it.
#[derive(Clone, PartialEq, Eq)]
pub struct SetUp {
    pub offer: Option<Offer>,
    /// One entry for each path of the facts, in the same order. None: a part of the offer.
    pub blockers: Vec<Option<Blocker>>,
}

impl HomeView<'_> {
    /// What a confirmation would save now. One router only: that of a path which is at home, then that
    /// of a home Wi-Fi with another router, then the first cable, then the first Wi-Fi.
    #[must_use]
    pub fn set_up(&self) -> SetUp {
        let mut blockers: Vec<Option<Blocker>> = self.facts.paths.iter().map(|p| self.blocker(p)).collect();
        let free = |blockers: &[Option<Blocker>]| -> Vec<&HomePath> {
            self.facts.paths.iter().zip(blockers).filter(|(_, b)| b.is_none()).map(|(p, _)| p).collect()
        };
        let rank = |p: &&HomePath| {
            let state = match self.path_state(p) {
                HomeState::Home => 0,
                HomeState::RouterChanged => 1,
                HomeState::Off | HomeState::Away | HomeState::Unknown => 2,
            };
            (state, p.role != IfaceRole::Ethernet)
        };
        let Some(mac) = free(&blockers).into_iter().min_by_key(rank).and_then(router) else { return SetUp { offer: None, blockers } };
        for (path, blocker) in self.facts.paths.iter().zip(&mut blockers) {
            if blocker.is_none() && router(path) != Some(mac) {
                *blocker = Some(Blocker::OtherRouter);
            }
        }
        let offer = self.offer(mac, &free(&blockers));
        SetUp { offer: Some(offer), blockers }
    }

    /// Why this path alone cannot be a home.
    fn blocker(&self, path: &HomePath) -> Option<Blocker> {
        if !self.fresh() {
            return Some(Blocker::OldFacts);
        }
        if path.ip.is_none() {
            return Some(Blocker::NotConnected);
        }
        if path.gateway_permanent {
            return Some(Blocker::PermanentRouter);
        }
        if router(path).is_none() {
            return Some(Blocker::RouterUnknown);
        }
        match (path.role, path.ssid.as_deref().is_some_and(|s| !s.is_empty()), self.joined_password(path)) {
            (IfaceRole::Ethernet, _, _) | (IfaceRole::Wifi, true, Some(true)) => None,
            (IfaceRole::Other, _, _) => Some(Blocker::OtherKind),
            (IfaceRole::Wifi, _, Some(false)) => Some(Blocker::NoPassword),
            (IfaceRole::Wifi, false, _) => Some(Blocker::NameUnknown),
            (IfaceRole::Wifi, true, None) => Some(Blocker::SecurityUnknown),
        }
    }

    /// The offer of the router `mac` with the paths that can be saved.
    fn offer(&self, mac: [u8; 6], paths: &[&HomePath]) -> Offer {
        let seen: Vec<Option<String>> = paths.iter().map(|p| p.ssid.clone().filter(|_| p.role == IfaceRole::Wifi)).collect();
        let saved = self.record.filter(|r| r.gateway_mac.is_some());
        let same_router = saved.is_some_and(|r| r.gateway_mac.as_deref().and_then(mac_octets) == Some(mac));
        let known_name = saved.is_some_and(|r| seen.iter().flatten().any(|s| r.ssids.contains(s)));
        let change = match self.active() {
            None => Change::First,
            Some(_) if same_router => Change::Same,
            Some(_) if known_name => Change::NewRouter,
            Some(_) => Change::OtherNetwork,
        };
        let keeps_names = same_router || change == Change::NewRouter;
        let old_names = saved.filter(|_| keeps_names).map_or(&[][..], |r| &r.ssids);
        let mut ssids: Vec<String> = Vec::new();
        for name in seen.iter().flatten().chain(old_names) {
            if !ssids.contains(name) && ssids.len() < MAX_HOME_SSIDS {
                ssids.push(name.clone());
            }
        }
        Offer { change, gateway_mac: mac_text(mac), ssids, seen }
    }
}

/// The MAC of the router of `path`, when it is known.
fn router(path: &HomePath) -> Option<[u8; 6]> {
    path.gateway_mac.as_deref().and_then(mac_octets)
}

/// One form for the record, for the hash of the offer and for the declined networks.
fn mac_text(mac: [u8; 6]) -> String {
    mac.map(|b| format!("{b:02x}")).join(":")
}
