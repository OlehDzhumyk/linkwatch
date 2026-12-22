//! `GET` and `POST /api/home` (task 0571, docs/design/home-mode.md §6 "API"). Who may do what: state
//! table 5 in [`caller`](crate::caller). The rules of a home network are in `lw_core::home_network`. No
//! log line has a Wi-Fi name, an address or a MAC.

use super::auth::require_post_auth;
use super::{ApiError, ApiResult, json_body, pairing_off};
use crate::caller::Caller;
use crate::guests::hash_hex;
use crate::home::{Held, HomeError, HomeStore};
use crate::home_network::{Blocker, Change, HomeState, Offer};
use crate::home_state::{next_scan_s, request_state, view};
use crate::live::LiveSnapshot;
use crate::model::{HomeRecord, IfaceRole};
use crate::{AppState, Peer, Role};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};

/// How this browser or command got in.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
enum HomeVia {
    /// On the measuring computer, with a `host` key or as a command of root: it can turn home mode on.
    Host,
    Full,
    View,
    /// Without a key: home mode gives full access to everyone on this network.
    Everyone,
}

/// `GET /api/home`, and the answer of a `POST`.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct HomeResponse {
    /// The state of this request.
    state: HomeState,
    via: HomeVia,
    /// Full access for everyone on the home network is on (task 0576).
    everyone: bool,
    /// Absent for a view-only device.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    details: Option<HomeDetails>,
}

/// What only an owner reads.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct HomeDetails {
    /// The home network; null while home mode is off.
    saved: Option<SavedHome>,
    /// The file of the home network is not valid, so home mode is off.
    bad_file: bool,
    /// The network of each measured path now.
    networks: Vec<HomeNetwork>,
    /// What "turn on" would save now; null when no path can be a home.
    offer: Option<HomeOffer>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct SavedHome {
    router_mac: Option<String>,
    ssids: Vec<String>,
    /// The day of the confirmation.
    confirmed: Option<String>,
    /// `POST {"everyone": true, "seen": ...}` sends it back.
    seen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct HomeNetwork {
    iface: String,
    role: IfaceRole,
    ssid: Option<String>,
    router_ip: Option<String>,
    router_mac: Option<String>,
    state: HomeState,
    /// Why the path is not a part of the offer; null when it is one.
    blocker: Option<Blocker>,
    /// The English text of `blocker`.
    reason: Option<String>,
    /// With `security_unknown`: the longest time until the next Wi-Fi scan. Null: no scan comes.
    next_scan_s: Option<u64>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct HomeOffer {
    change: Change,
    router_mac: String,
    /// The Wi-Fi names that the home will have.
    ssids: Vec<String>,
    /// `POST {"on": true, "seen": ...}` sends it back.
    seen: String,
    /// The owner said "no" to this network.
    declined: bool,
}

/// The hash of what a page or a command shows before the question: the change, the router and the Wi-Fi
/// names that the record will have. JSON keeps two values apart.
fn seen_hash(o: &Offer) -> String {
    hash_hex(&serde_json::json!([o.change, o.gateway_mac, o.ssids]).to_string())
}

/// The hash of what is shown before the question for "full access for everyone": the saved home, for which
/// the choice counts, not the network of now.
fn saved_hash(r: &HomeRecord) -> String {
    hash_hex(&serde_json::json!(["everyone", r.gateway_mac, r.ssids]).to_string())
}

/// The declined networks of the offer: a hash of the Wi-Fi name (null for a cable) and the router.
fn network_hashes(o: &Offer) -> impl Iterator<Item = String> {
    o.seen.iter().map(|ssid| hash_hex(&serde_json::json!([ssid, o.gateway_mac]).to_string()))
}

/// Why a path is not a part of the offer. The UI words the code in its languages.
fn blocker_text(blocker: Blocker, next_scan_s: Option<u64>) -> String {
    let text = match (blocker, next_scan_s) {
        (Blocker::OldFacts, _) => "the last read of this network is too old; try again in some seconds",
        (Blocker::NotConnected, _) => "it has no connection now",
        (Blocker::PermanentRouter, _) => {
            "the router has a permanent neighbour entry (ip neigh), which is the same on each network, so linkwatch cannot tell \
             which router answers; delete this entry"
        }
        (Blocker::RouterUnknown, _) => "the MAC address of the router is not known now; try again in some seconds",
        (Blocker::OtherKind, _) => "only a cable or a Wi-Fi can be your home network",
        (Blocker::NameUnknown, _) => "the name of this Wi-Fi is hidden or not known now",
        (Blocker::NoPassword, _) => "this Wi-Fi has no password, so it cannot be your home network",
        (Blocker::SecurityUnknown, Some(s)) => {
            let min = s.div_ceil(60).max(1);
            return format!("linkwatch does not know yet if this Wi-Fi has a password; the next scan comes in about {min} min at most");
        }
        (Blocker::SecurityUnknown, None) => {
            "linkwatch does not know if this Wi-Fi has a password, and scan_s = 0 in the configuration prevents the scan that shows it"
        }
        (Blocker::OtherRouter, _) => "it has another router, so it is not a part of this home network",
    };
    text.into()
}

/// The networks and the offer of now.
fn now_seen(store: &HomeStore, record: Option<&HomeRecord>, s: &LiveSnapshot) -> (Vec<HomeNetwork>, Option<Offer>) {
    let (rules, now) = (view(store, record, s), chrono::Utc::now());
    let set_up = rules.set_up();
    let network = |(p, blocker): (&crate::model::HomePath, &Option<Blocker>)| {
        let next_scan_s = blocker.filter(|b| *b == Blocker::SecurityUnknown).and_then(|_| next_scan_s(store, s, &p.iface, now));
        HomeNetwork {
            iface: p.iface.clone(),
            role: p.role,
            ssid: p.ssid.clone(),
            router_ip: p.gateway_ip.map(|ip| ip.to_string()),
            router_mac: p.gateway_mac.clone(),
            state: rules.path_state(p),
            blocker: *blocker,
            reason: blocker.map(|b| blocker_text(b, next_scan_s)),
            next_scan_s,
        }
    };
    (s.home.paths.iter().zip(&set_up.blockers).map(network).collect(), set_up.offer)
}

fn details(st: &AppState) -> Option<HomeDetails> {
    let (store, held) = (st.home.store()?, st.home.held());
    let (networks, offer) = st.live.read(|s| now_seen(store, held.record(), s));
    let declined = |hash: &String| held.record().is_some_and(|r| r.declined.contains(hash));
    Some(HomeDetails {
        saved: held.record().filter(|r| r.enabled).map(|r| SavedHome {
            router_mac: r.gateway_mac.clone(),
            ssids: r.ssids.clone(),
            confirmed: r.confirmed.clone(),
            seen: saved_hash(r),
        }),
        bad_file: matches!(held, Held::Bad),
        networks,
        offer: offer.map(|o| {
            let (seen, declined) = (seen_hash(&o), network_hashes(&o).all(|h| declined(&h)));
            HomeOffer { change: o.change, router_mac: o.gateway_mac, ssids: o.ssids, seen, declined }
        }),
    })
}

fn answer(st: &AppState, role: Role, caller: &Caller, peer: Peer) -> ApiResult {
    let via = match role {
        Role::View => HomeVia::View,
        _ if caller.host => HomeVia::Host,
        _ if caller.keyless() => HomeVia::Everyone,
        _ => HomeVia::Full,
    };
    let details = role.owner().then(|| details(st)).flatten();
    let everyone = st.home.record().is_some_and(|r| r.everyone_on(crate::everyone::owner_now(st).as_deref()));
    Ok(json_body(&HomeResponse { state: request_state(st, caller.host, peer), via, everyone, details }))
}

/// `GET /api/home`: the state of this request; the networks and the offer for an owner only.
pub(super) async fn home_get(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
) -> ApiResult {
    // `view = "open"` lets a GET through without a credential: it must not tell that this is home.
    if role == Role::Anonymous {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "sign in to see the state of home mode".into()));
    }
    if let Some(why) = pairing_off(&st) {
        return Err(ApiError(StatusCode::FORBIDDEN, why.into()));
    }
    answer(&st, role, &caller, peer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeRequest {
    #[serde(default)]
    on: Option<bool>,
    /// The `seen` of the offer that the person confirmed.
    #[serde(default)]
    seen: Option<String>,
    #[serde(default)]
    decline: bool,
    #[serde(default)]
    everyone: Option<bool>,
}

const ONLY_HOST_EVERYONE: &str = "only the computer that runs linkwatch can do this: sudo linkwatch web home everyone on";
const NEEDS_HOME: &str = "full access for everyone needs home mode: turn it on first: sudo linkwatch web home on";
const ONLY_HOST: &str = "only the computer that runs linkwatch can do this: sudo linkwatch web home on";
const CHANGED: &str = "the network changed after you looked at it; look again, nothing was saved";
const ALREADY_HOME: &str = "home mode is on for this network; turn it off instead";
const BAD_FILE: &str = "the file of the home network is not valid: run linkwatch check";

/// The offer of now, or the reason of each path that has none.
fn offer_now(store: &HomeStore, held: &Held, s: &LiveSnapshot) -> Result<Offer, HomeError> {
    let (networks, offer) = now_seen(store, held.record(), s);
    let reasons = || networks.iter().filter_map(|n| Some(format!("{}: {}", n.iface, n.reason.as_ref()?))).collect::<Vec<_>>();
    offer.ok_or_else(|| HomeError::Refused(format!("no network can be your home now. {}", reasons().join(". "))))
}

/// Home mode on, or a new router: only what the person saw is saved. "Everyone" is off after it.
fn turn_on(st: &AppState, seen: &str) -> Result<(), HomeError> {
    st.home.change(|store, held| {
        let offer = st.live.read(|s| offer_now(store, held, s))?;
        if seen_hash(&offer) != seen {
            return Err(HomeError::Refused(CHANGED.into()));
        }
        let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
        Ok(Some(offer.record(held.record().unwrap_or(&HomeRecord::default()), day)))
    })
}

/// "No" to the offer of now: it is not shown again for these networks.
fn decline(st: &AppState) -> Result<(), HomeError> {
    st.home.change(|store, held| {
        if matches!(held, Held::Bad) {
            return Err(HomeError::Refused(BAD_FILE.into()));
        }
        let offer = st.live.read(|s| offer_now(store, held, s))?;
        if offer.change == Change::Same {
            return Err(HomeError::Refused(ALREADY_HOME.into()));
        }
        let old = held.record().cloned().unwrap_or_default();
        let new = network_hashes(&offer).fold(old.clone(), |r, hash| r.with_declined(hash));
        Ok((new != old).then_some(new))
    })
}

/// Full access for everyone in the saved home that the person saw. The record stays as it is but for the
/// choice. It counts for each request only at home (`crate::everyone`), so the network of now has no say.
fn turn_on_everyone(st: &AppState, seen: &str) -> Result<(), HomeError> {
    st.home.change(|_, held| {
        let record = held.record().filter(|r| r.enabled).ok_or_else(|| HomeError::Refused(NEEDS_HOME.into()))?;
        if saved_hash(record) != seen {
            return Err(HomeError::Refused(CHANGED.into()));
        }
        let owner = crate::everyone::owner_now(st).ok_or(HomeError::Unavailable)?;
        Ok(Some(record.with_everyone(owner)))
    })
}

/// Ends the choice "everyone", and tells the 5 s pass.
pub(super) fn end_everyone(st: &AppState) -> Result<(), ApiError> {
    let ended = st.home.end_everyone().map_err(home_error);
    crate::everyone::note(st);
    ended
}

pub(super) fn home_error(e: HomeError) -> ApiError {
    match e {
        HomeError::Unavailable => ApiError(StatusCode::SERVICE_UNAVAILABLE, "home mode is not available in this process".into()),
        HomeError::Refused(why) => ApiError(StatusCode::CONFLICT, why),
        HomeError::Write(why) => {
            tracing::warn!("web: the home network was not saved; run `linkwatch check`");
            ApiError(StatusCode::INTERNAL_SERVER_ERROR, why)
        }
    }
}

/// `POST /api/home` `{"on": true, "seen": "<hash>"}`, `{"on": false}`, `{"decline": true}`,
/// `{"everyone": true, "seen": "<hash>"}` or `{"everyone": false}`. The answer is that of the `GET` after
/// the change. "On" ends the choice "everyone", also for the same router.
pub(super) async fn home_post(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Extension(caller): Extension<Caller>,
    Extension(peer): Extension<Peer>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    require_post_auth(&st, &headers, pairing_off(&st).unwrap_or(""))?;
    let bad = |why: String| ApiError(StatusCode::BAD_REQUEST, why);
    let req: HomeRequest = serde_json::from_slice(&body).map_err(|e| bad(format!("invalid request: {e}")))?;
    let only_host = |why: &str| Err(ApiError(StatusCode::FORBIDDEN, why.into()));
    let (done, what) = match (req.on, req.everyone, req.seen, req.decline) {
        (Some(false), None, None, false) => (st.home.turn_off(), "home mode is off"),
        (None, Some(false), None, false) => (st.home.end_everyone(), "full access for everyone on the home network is off"),
        (Some(true), None, _, false) | (None, None, None, true) if !caller.host => return only_host(ONLY_HOST),
        (None, Some(true), _, false) if !caller.host => return only_host(ONLY_HOST_EVERYONE),
        (Some(true), None, Some(seen), false) => (turn_on(&st, &seen), "home mode is on"),
        (None, Some(true), Some(seen), false) => {
            (turn_on_everyone(&st, &seen), "full access for everyone on the home network is on; a device needs no sign-in there")
        }
        (None, None, None, true) => (decline(&st), "the offer of home mode was declined"),
        _ => {
            let why = "give one of \"on\": true with \"seen\", \"on\": false, \"everyone\": true with \"seen\", \
                       \"everyone\": false and \"decline\": true";
            return Err(bad(why.into()));
        }
    };
    done.map_err(home_error)?;
    crate::everyone::note(&st);
    tracing::info!("web: {what}");
    answer(&st, role, &caller, peer)
}
