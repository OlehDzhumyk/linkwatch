//! The listen address and the token source of the web UI (task 0440, docs/design/web-token.md
//! §2.3, §2.7, §4): the config token wins, then the token file; only a good token file moves an
//! absent `listen` to the home network.

use super::Web;
use crate::credentials::FileToken;
use std::net::SocketAddr;

/// Default listen address without a token file: local only, because the UI shows addresses,
/// Wi-Fi names and neighbour networks.
pub const LOCAL_LISTEN: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 8080);

/// Default listen address with a token file: every IPv4 address of the device. Not `[::]`: a
/// global IPv6 address can be reachable from the internet when the router firewall lets it.
pub const LAN_LISTEN: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 8080);

/// Where the web token comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSource {
    /// `[web] token` in the config.
    Config,
    /// The token file.
    File,
    /// The token file exists but is not valid: the UI shows only the sign-in page.
    BadFile,
    /// No token: the UI is open to everyone who can reach the listen address (as before 0440).
    None,
}

/// The resolved web settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebPlan {
    pub listen: SocketAddr,
    pub source: TokenSource,
}

impl Web {
    /// The listen address and the token source, from the config and the state of the token file.
    pub fn resolve(&self, file: &FileToken) -> WebPlan {
        let source = match (&self.token, file) {
            (Some(_), _) => TokenSource::Config,
            (None, FileToken::Good(_)) => TokenSource::File,
            (None, FileToken::Bad(_) | FileToken::NoAccess(_)) => TokenSource::BadFile,
            (None, FileToken::Missing) => TokenSource::None,
        };
        let default = if source == TokenSource::File { LAN_LISTEN } else { LOCAL_LISTEN };
        WebPlan { listen: self.listen.unwrap_or(default), source }
    }
}
