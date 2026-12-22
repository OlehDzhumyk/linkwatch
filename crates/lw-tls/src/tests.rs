//! Handshakes with a local server in memory: which certificates the client accepts.

use super::{connector, connector_for};
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{CertificateError, Error, RootCertStore, SupportedProtocolVersion, version};
use std::sync::Arc;
use tokio_rustls::{TlsAcceptor, TlsConnector};

const HOST: &str = "alerts.example.com";

struct Server {
    ca: CertificateDer<'static>,
    leaf: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
}

/// A server certificate for `HOST`, signed by a CA of its own. `expired`: valid only in 2001.
fn server(expired: bool) -> Server {
    let mut ca_params = CertificateParams::new(Vec::new()).unwrap();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_key = KeyPair::generate().unwrap();
    let ca = ca_params.self_signed(&ca_key).unwrap().der().clone();
    let mut params = CertificateParams::new(vec![HOST.to_string()]).unwrap();
    if expired {
        params.not_before = rcgen::date_time_ymd(2001, 1, 1);
        params.not_after = rcgen::date_time_ymd(2001, 2, 1);
    }
    let key = KeyPair::generate().unwrap();
    let leaf = params.signed_by(&key, &Issuer::new(ca_params, ca_key)).unwrap().der().clone();
    Server { ca, leaf, key: PrivatePkcs8KeyDer::from(key.serialize_der()) }
}

fn trusting(ca: &CertificateDer<'static>) -> TlsConnector {
    let mut roots = RootCertStore::empty();
    roots.add(ca.clone()).unwrap();
    connector_for(roots).unwrap()
}

/// One handshake over a pipe: the error that the client reports, if any.
async fn handshake(
    client: TlsConnector,
    server: &Server,
    host: &'static str,
    versions: &[&'static SupportedProtocolVersion],
) -> Result<(), Error> {
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![server.leaf.clone()], PrivateKeyDer::Pkcs8(server.key.clone_key()))
        .unwrap();
    let (near, far) = tokio::io::duplex(64 * 1024);
    let (seen, _) =
        tokio::join!(client.connect(ServerName::try_from(host).unwrap(), near), TlsAcceptor::from(Arc::new(config)).accept(far));
    match seen {
        Ok(_) => Ok(()),
        Err(e) => Err(e.get_ref().and_then(|e| e.downcast_ref::<Error>()).cloned().expect("a TLS error")),
    }
}

#[tokio::test]
async fn a_trusted_certificate_for_the_host_is_accepted_with_tls_1_2_and_1_3() {
    let server = server(false);
    for version in [&version::TLS12, &version::TLS13] {
        let seen = handshake(trusting(&server.ca), &server, HOST, &[version]).await;
        assert_eq!(seen, Ok(()), "{version:?}");
    }
}

#[tokio::test]
async fn a_certificate_for_another_host_is_refused() {
    let server = server(false);
    let seen = handshake(trusting(&server.ca), &server, "other.example.com", rustls::ALL_VERSIONS).await;
    assert!(
        matches!(seen, Err(Error::InvalidCertificate(CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. }))),
        "{seen:?}"
    );
}

#[tokio::test]
async fn an_expired_certificate_is_refused() {
    let server = server(true);
    let seen = handshake(trusting(&server.ca), &server, HOST, rustls::ALL_VERSIONS).await;
    assert!(
        matches!(seen, Err(Error::InvalidCertificate(CertificateError::Expired | CertificateError::ExpiredContext { .. }))),
        "{seen:?}"
    );
}

/// The connector that the extensions use trusts the public roots only, not a CA of the local network.
#[tokio::test]
async fn the_public_connector_refuses_an_unknown_ca() {
    let server = server(false);
    let seen = handshake(connector().unwrap(), &server, HOST, rustls::ALL_VERSIONS).await;
    assert_eq!(seen, Err(Error::InvalidCertificate(CertificateError::UnknownIssuer)));
}
