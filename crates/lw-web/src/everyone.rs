//! "Full access for everyone" (task 0576, docs/design/home-mode.md §6, E1-E7). The rules are in
//! `lw_core::home_network`; here is what they need from a request, the question for the route back to the
//! peer, and the flag that tells the 5 s pass to read the scan cache. The rights: state table 2 in
//! [`caller`](crate::caller).
//!
//! Each request is judged: first all rules without the route, under the read lock of the live state. Only
//! when they hold, the kernel is asked, on a blocking thread and without a lock. Then all rules again with
//! the route and the facts of that moment. No answer in time, no place, or no function: no access.

use crate::access::{host_allowed, host_name};
use crate::api::{is_json, same_origin};
use crate::caller::{Ends, LocalAddr};
use crate::guests::owner_fingerprint;
use crate::home_network::{EveryoneAsk, HomeRequest, Refusal, RouteBack};
use crate::home_state::view;
use crate::model::PeerRoute;
use crate::token::Access;
use crate::{AppState, limits};
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{Semaphore, watch};

/// Asks the kernel for the route from the own address (second) back to the peer (first), now.
pub type RouteReader = fn(SocketAddr, SocketAddr) -> Option<PeerRoute>;

/// Headers of a proxy on another device: the client is not the peer.
const PROXY_HEADERS: [&str; 4] = ["forwarded", "x-forwarded-for", "x-real-ip", "via"];

/// Why a device without a key gets 403.
pub(crate) const NO_KEY: &str = "this device has access because home mode is open to everyone on this network; it has no sign-in of \
                                 its own, so it cannot see or change the devices: sign in at /signin";

/// Why such a device gets 403 for a probe of another target than the router.
#[cfg(feature = "router-audit")]
pub(crate) const ONLY_ROUTER: &str = "this device has access because home mode is open to everyone on this network; it has no sign-in of \
                                      its own, so it can probe only the router of the home network: sign in at /signin";

/// One request as the rules see it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    ends: Ends,
    direct: bool,
    same_origin: bool,
}

/// What the rules need from `req`. None: an end of the connection is not known.
pub(crate) fn ask_of(req: &Request) -> Option<Ask> {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>()?.0;
    let local = req.extensions().get::<LocalAddr>()?.0;
    let headers = req.headers();
    let api = req.uri().path().starts_with("/api/");
    let named = headers.contains_key(header::ORIGIN);
    let same_origin = if matches!(*req.method(), Method::GET | Method::HEAD) {
        // A browser sends no `Origin` with a read of its own site. The page of another site cannot read the
        // answer, but its reads would cost work on the host.
        !api || !named || same_origin(headers)
    } else {
        named && same_origin(headers) && (!api || is_json(headers))
    };
    Some(Ask { ends: Ends { peer, local }, direct: direct(headers), same_origin })
}

/// E6: one `Host` with a name that no web page can bind to this address, and no header of a proxy.
fn direct(headers: &HeaderMap) -> bool {
    let mut hosts = headers.get_all(header::HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else { return false };
    let named = host.to_str().is_ok_and(|h| host_name(h).is_some_and(|name| !name.is_empty()) && host_allowed(h));
    named && !PROXY_HEADERS.iter().any(|name| headers.contains_key(*name))
}

/// The ends of the connection when every rule holds for the request now.
pub(crate) async fn let_in(st: &AppState, ask: Ask) -> Option<Ends> {
    if rules(st, &ask, None) != Err(Refusal::Route) {
        return None;
    }
    let route = route_back(st, ask.ends).await?;
    rules(st, &ask, Some(&route)).is_ok().then_some(ask.ends)
}

/// Whether every rule still holds for the connection `ends` of a request that was let in.
pub(crate) async fn still_in(st: &AppState, ends: Ends) -> bool {
    let_in(st, Ask { ends, direct: true, same_origin: true }).await.is_some()
}

/// Completes when a live stream of the connection `ends` is not let in any more. The first look is at once:
/// the choice can end between the guard and the handler.
pub(crate) async fn ended(st: &AppState, ends: Ends) {
    while still_in(st, ends).await {
        tokio::time::sleep(limits::EVERYONE_LOOK).await;
    }
}

/// The router of the home network that the connection `ends` comes from: its address and its MAC. None: not
/// from home now, or the address is not known.
#[cfg(feature = "router-audit")]
pub(crate) fn home_router(st: &AppState, ends: Ends) -> Option<(std::net::Ipv4Addr, Option<String>)> {
    let (store, record) = (st.home.store()?, st.home.record());
    st.live.read(|s| {
        let path = view(store, record.as_ref(), s).home_path(&from(ends))?;
        Some((path.gateway_ip?, path.gateway_mac.clone()))
    })
}

/// The connection as the home rules see it: never a host request, which has a key.
fn from(ends: Ends) -> HomeRequest {
    HomeRequest { host: false, peer: ends.peer.ip(), local: Some(ends.local.ip()) }
}

/// E1-E7 with the record, the owner token and the facts of this moment.
fn rules(st: &AppState, ask: &Ask, route: Option<&PeerRoute>) -> Result<(), Refusal> {
    let (Some(store), record, owner) = (st.home.store(), st.home.record(), owner_now(st)) else { return Err(Refusal::ChoiceOff) };
    let ask = EveryoneAsk { request: from(ask.ends), owner: owner.as_deref(), direct: ask.direct, same_origin: ask.same_origin };
    let route = route.map(|r| RouteBack { iface: &r.iface, via_gateway: r.via_gateway });
    st.live.read(|s| view(store, record.as_ref(), s).everyone(&ask, route))
}

/// The fingerprint of the owner token of now. None: an open or a locked server.
pub(crate) fn owner_now(st: &AppState) -> Option<String> {
    match st.tokens.access() {
        Access::Token(t) => Some(owner_fingerprint(&t)),
        Access::Open | Access::Locked => None,
    }
}

/// The answer of the kernel. The place is free only when the question has ended, also when nobody waits for
/// it any more, so the number of blocked threads is bounded.
async fn route_back(st: &AppState, ends: Ends) -> Option<PeerRoute> {
    let read = st.home.store()?.route?;
    let answer = async {
        let place = st.route_lookups.clone().acquire_owned().await.ok()?;
        let question = move || {
            let route = read(ends.peer, ends.local);
            drop(place);
            route
        };
        tokio::task::spawn_blocking(question).await.ok()?
    };
    tokio::time::timeout(limits::ROUTE_WAIT, answer).await.ok()?
}

/// The places of [`limits::ROUTE_LOOKUPS`].
pub(crate) fn places() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(limits::ROUTE_LOOKUPS))
}

/// The routes of the keys, of pairing and of the sign-in links are closed without a key.
pub(crate) fn refused(path: &str) -> Option<Response> {
    let of_keys = path == "/pair" || ["/api/pair", "/api/credentials", "/api/host/"].iter().any(|p| path.starts_with(p));
    of_keys.then(|| (StatusCode::FORBIDDEN, NO_KEY).into_response())
}

/// Writes "everyone is on" to the live state: at the start, after each change of the record, and in
/// [`keep`]. A choice of another owner token, or of a server that has no token now, ends in the file: with
/// the tokens A, B, A it must not come back. A locked server does not know its token, so it only has no
/// choice. Gives false when the file could not be written; the choice is off in this case too.
pub(crate) fn note(st: &AppState) -> bool {
    let (record, owner) = (st.home.record(), owner_now(st));
    let on = record.as_ref().is_some_and(|r| r.everyone_on(owner.as_deref()));
    if st.live.read(|s| s.home.everyone_on) != on {
        st.live.update(|s| s.home.everyone_on = on);
    }
    let of_other = !on && record.is_some_and(|r| r.everyone_for.is_some());
    if !of_other || matches!(st.tokens.access(), Access::Locked) {
        return true;
    }
    let ended = st.home.end_everyone_of_others(owner.as_deref()).is_ok();
    if ended {
        tracing::info!("web: the web token changed, so full access for everyone on the home network ended");
    }
    ended
}

/// Runs [`note`] until `stop`: the file and the token can change without a request.
pub(crate) async fn keep(st: AppState, mut stop: watch::Receiver<bool>) {
    let mut told = false;
    loop {
        if note(&st) {
            told = false;
        } else if !std::mem::replace(&mut told, true) {
            tracing::warn!("web: the end of full access for everyone was not saved; it is off for the token of now; run `linkwatch check`");
        }
        tokio::select! {
            _ = stop.wait_for(|v| *v) => return,
            () = tokio::time::sleep(limits::EVERYONE_KEEP) => {}
        }
    }
}
