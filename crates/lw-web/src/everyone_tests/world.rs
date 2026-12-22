//! The host, the server and the requests of the tests of "everyone". Documentation values only.

use super::*;

pub(crate) const CABLE: &str = "192.0.2.10";
pub(crate) const WIFI: &str = "192.0.2.11";
/// The Wi-Fi address of D8.
pub(crate) const WIFI_ELSEWHERE: &str = "198.51.100.11";
pub(crate) const DEVICE: &str = "192.0.2.50";
pub(crate) const ROUTER_IP: &str = "192.0.2.1";
pub(crate) const ROUTER: &str = "00:00:5e:00:53:01";
pub(crate) const OTHER_ROUTER: &str = "00:00:5e:00:53:02";
pub(crate) const VIEW: &str = "viewsecretviewsecretview23";
pub(crate) const LAPTOP: &str = "fullsecretfullsecretfull23";
pub(crate) const DESK: &str = "hostsecrethostsecrethost23";
pub(crate) const HOST_LINE: &str = "Host: 192.0.2.10:8080";
pub(crate) const ORIGIN_LINE: &str = "Origin: http://192.0.2.10:8080";
pub(crate) const JSON_LINE: &str = "Content-Type: application/json";

// ---------- the host ----------

/// The answer of the kernel in the good case, also for a peer that another rule refuses. The two ends the
/// other way round are a failed lookup.
pub(crate) fn by_local(peer: SocketAddr, local: SocketAddr) -> Option<PeerRoute> {
    let right = peer.port() == 40000 && local.port() == 8080;
    let iface = match local.ip().to_canonical().to_string().as_str() {
        CABLE => "eth0",
        WIFI | WIFI_ELSEWHERE => "wlo1",
        _ => return None,
    };
    right.then(|| PeerRoute { iface: iface.into(), via_gateway: false })
}

/// What the service has on its host: D1, with the choice on.
pub(crate) struct World {
    pub(crate) facts: HomeFacts,
    pub(crate) record: HomeRecord,
    pub(crate) route: Option<RouteReader>,
}

pub(crate) fn path(iface: &str, role: IfaceRole, ip: &str, ssid: Option<&str>) -> HomePath {
    HomePath {
        iface: iface.into(),
        role,
        ip: ip.parse().ok(),
        prefix: Some(24),
        gateway_ip: ROUTER_IP.parse().ok(),
        route_gateway_ip: ROUTER_IP.parse().ok(),
        gateway_mac: Some(ROUTER.into()),
        gateway_permanent: false,
        ssid: ssid.map(Into::into),
        bssid: ssid.map(|_| "00:00:5e:00:53:a0".into()),
        password: if ssid.is_some() { WifiPassword::Yes } else { WifiPassword::NotKnown },
    }
}

pub(crate) fn own(iface: &str, ip: &str, prefix: u8) -> OwnAddr {
    OwnAddr { iface: iface.into(), ip: ip.parse().unwrap(), prefix: Some(prefix) }
}

impl World {
    pub(crate) fn new() -> Self {
        let paths = vec![path("eth0", IfaceRole::Ethernet, CABLE, None), path("wlo1", IfaceRole::Wifi, WIFI, Some("TestNet"))];
        let addrs = vec![own("lo", "127.0.0.1", 8), own("eth0", CABLE, 24), own("wlo1", WIFI, 24)];
        let on = HomeRecord::default().turned_on(ROUTER.into(), vec!["TestNet".into()], "2026-12-01".into());
        Self {
            facts: HomeFacts { read_boot_ns: Some(BOOT_NS.get()), paths, own_addrs: Some(addrs), everyone_on: false },
            record: on.with_everyone(owner_fingerprint(TOK)),
            route: Some(by_local),
        }
    }

    pub(crate) fn with(change: impl FnOnce(&mut Self)) -> Self {
        let mut w = Self::new();
        change(&mut w);
        w
    }

    pub(crate) fn eth(&mut self) -> &mut HomePath {
        &mut self.facts.paths[0]
    }

    pub(crate) fn wifi(&mut self) -> &mut HomePath {
        &mut self.facts.paths[1]
    }

    pub(crate) fn add_addr(&mut self, iface: &str, ip: &str) {
        self.facts.own_addrs.as_mut().unwrap().push(own(iface, ip, 24));
    }

    pub(crate) fn no_ipv4(&mut self, iface: &str) {
        self.facts.own_addrs.as_mut().unwrap().retain(|a| a.iface != iface);
        self.facts.paths.iter_mut().filter(|p| p.iface == iface).for_each(|p| p.ip = None);
    }

    /// The Wi-Fi of D8: another network with its own subnet.
    pub(crate) fn wifi_elsewhere(&mut self) {
        self.no_ipv4("wlo1");
        self.add_addr("wlo1", WIFI_ELSEWHERE);
        let other = path("wlo1", IfaceRole::Wifi, WIFI_ELSEWHERE, Some("OtherNet"));
        let gateway = "198.51.100.1".parse().ok();
        *self.wifi() = HomePath {
            gateway_ip: gateway,
            route_gateway_ip: gateway,
            gateway_mac: Some(OTHER_ROUTER.into()),
            password: WifiPassword::NotKnown,
            ..other
        };
    }

    /// A server on this host with a key of each kind, which all end in two days.
    pub(crate) fn server(&self, dir: &Path) -> AppState {
        self.server_with(dir, None)
    }

    pub(crate) fn server_with(&self, dir: &Path, token_file: Option<TokenFile>) -> AppState {
        let soon = (chrono::Utc::now() + chrono::TimeDelta::days(2)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let keys = [("desk", KeyKind::Host, DESK), ("laptop", KeyKind::Full, LAPTOP), ("tv", KeyKind::View, VIEW)];
        write_list(dir, &list(keys.map(|(name, kind, s)| GuestEntry { expires: soon.clone(), ..key(name, kind, s) }).into()));
        home::write(&home::path(dir), &self.record).unwrap();
        let live = Live::new();
        live.update(|s| s.home = self.facts.clone());
        set_synced(&live, Some(true));
        let token = token_file.is_none().then(|| TOK.to_string());
        let home = Some(HomeStore { route: self.route, ..home_store(dir) });
        let opts = WebRouterOpts { guests: Some(store(dir)), home, token_file, ..Default::default() };
        let (stop, stop_rx) = watch::channel(false);
        std::mem::forget(stop); // The server never stops in a test.
        AppState::new(live, dir.to_path_buf(), None, token, None, opts, stop_rx)
    }
}

pub(crate) fn in_file(dir: &Path) -> HomeRecord {
    match home::read(&home::path(dir)) {
        home::HomeRead::Good(r) => r,
        _ => panic!("not a good home file"),
    }
}

/// Makes each write of the home file fail.
pub(crate) fn block_writes(dir: &Path) {
    std::fs::create_dir(dir.join(".web-home.toml.new")).unwrap();
}

// ---------- requests ----------

/// One request with exactly these headers. The default is a device of the home network without a key.
#[derive(Clone)]
pub(crate) struct Try {
    pub(crate) line: (&'static str, &'static str),
    pub(crate) peer: &'static str,
    pub(crate) local: &'static str,
    pub(crate) headers: Vec<String>,
    pub(crate) body: String,
}

impl Try {
    pub(crate) fn get(path: &'static str) -> Self {
        Self { line: ("GET", path), peer: DEVICE, local: CABLE, headers: vec![HOST_LINE.into()], body: String::new() }
    }

    pub(crate) fn post(path: &'static str, body: &str) -> Self {
        let headers = [HOST_LINE, ORIGIN_LINE, JSON_LINE].map(String::from).into();
        Self { line: ("POST", path), headers, body: body.into(), ..Self::get(path) }
    }

    pub(crate) fn head(path: &'static str) -> Self {
        Self { line: ("HEAD", path), ..Self::get(path) }
    }

    pub(crate) fn add(mut self, header: &str) -> Self {
        self.headers.push(header.into());
        self
    }

    /// To another own address, as a browser does: with its `Host` and `Origin`.
    pub(crate) fn to(mut self, local: &'static str) -> Self {
        self.local = local;
        self.headers.iter_mut().for_each(|h| *h = h.replace(CABLE, local));
        self
    }

    /// Without the headers of this name.
    pub(crate) fn without(&mut self, name: &str) {
        self.headers.retain(|h| !h.starts_with(&format!("{name}: ")));
    }

    pub(crate) fn request(&self) -> axum::extract::Request {
        let mut r = axum::http::Request::builder().method(self.line.0).uri(self.line.1);
        for (k, v) in self.headers.iter().map(|h| h.split_once(": ").unwrap()) {
            r = r.header(k, v);
        }
        r.extension(ConnectInfo(SocketAddr::new(self.peer.parse().unwrap(), 40000)))
            .extension(LocalAddr(SocketAddr::new(self.local.parse().unwrap(), 8080)))
            .body(axum::body::Body::from(self.body.clone()))
            .unwrap()
    }

    /// The answer of the whole server. Without a full key no answer sets a sign-in cookie, so this is
    /// checked for each request of this file.
    pub(crate) async fn send(&self, st: &AppState) -> Response {
        let r = router(st.clone()).call(self.request()).await.unwrap();
        let cookies: Vec<_> = r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).collect();
        let new_key = cookies.iter().any(|c| c.starts_with("linkwatch_token="));
        assert!(!new_key || self.headers.iter().any(|h| h.contains(LAPTOP)), "{:?} got a key: {cookies:?}", self.line);
        r
    }

    pub(crate) async fn code(&self, st: &AppState) -> u16 {
        self.send(st).await.status().as_u16()
    }

    pub(crate) async fn text(&self, st: &AppState) -> (u16, String) {
        text(self.send(st).await).await
    }
}

pub(crate) async fn text(r: Response) -> (u16, String) {
    let code = r.status().as_u16();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
    (code, String::from_utf8_lossy(&bytes).into_owned())
}
