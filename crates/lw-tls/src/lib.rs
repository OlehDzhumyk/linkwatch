//! TLS client setup shared by the extensions that talk HTTPS: the CVE lookup (`cve`) and the
//! webhook alerts (`alerts`). `rustls` with the `ring` crypto provider (ADR 0019). The crate `lw-tls`
//! is built only when one of them is on: `lw-router` (feature `cve`) and `lw-notify` (feature
//! `alerts`) depend on it.
//!
//! Webhook requests can carry a bearer token, so secrets travel over this stack. Certificates are
//! verified against `webpki-roots`.

use std::sync::Arc;
use tokio_rustls::TlsConnector;

#[cfg(test)]
mod tests;

pub fn connector() -> anyhow::Result<TlsConnector> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    connector_for(roots)
}

/// The one client setup. The provider is named here, not taken from the process default: no caller
/// can change it.
fn connector_for(roots: rustls::RootCertStore) -> anyhow::Result<TlsConnector> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| anyhow::anyhow!("TLS config error: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(cfg)))
}
