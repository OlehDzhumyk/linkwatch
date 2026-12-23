//! The host of an `https://` webhook in the TLS handshake. An error names the key
//! `alerts.webhook_url`, not its value.

use rustls::pki_types::ServerName;
use rustls::{CertificateError, Error};

/// The name for the handshake. `parse_webhook_url` takes more hosts than TLS does.
pub(crate) fn server_name(host: &str) -> anyhow::Result<ServerName<'static>> {
    ServerName::try_from(host.to_owned())
        .map_err(|_| anyhow::anyhow!("alerts.webhook_url: the host is not valid for https:// (write a DNS name or an IP address)"))
}

/// The error of a handshake. The rustls text of a wrong name holds the host and the names of the
/// certificate, so it has a fixed text; the other texts of rustls hold no name.
pub(crate) fn handshake_error(e: std::io::Error) -> anyhow::Error {
    match e.get_ref().and_then(|inner| inner.downcast_ref::<Error>()) {
        Some(Error::InvalidCertificate(CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. })) => {
            anyhow::anyhow!("alerts.webhook_url: the certificate of the server is for another host name")
        }
        _ => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Alerts;
    use crate::on::{AlertMsg, post_alert};

    fn all_forms(e: &anyhow::Error) -> String {
        format!("{e}\n{e:#}\n{e:?}\n{:?}", e.chain().map(ToString::to_string).collect::<Vec<_>>())
    }

    /// The parser of the address takes these hosts; TLS does not. No connection is made.
    #[tokio::test]
    async fn a_host_that_tls_refuses_names_the_key_and_not_the_value() {
        let msg = AlertMsg { key: "k".into(), title: "t".into(), body: "b".into(), urgent: false };
        for url in ["https://fake-1..example.com/fake-2", "https://fake!1:8443/fake-2", "https://[::fake-1]/fake-2"] {
            let cfg = Alerts { webhook_url: Some(url.into()), ..Default::default() };
            let text = all_forms(&post_alert(&cfg, &msg).await.unwrap_err());
            assert!(text.starts_with("alerts.webhook_url: the host is not valid for https://"), "{text}");
            assert!(!text.contains("fake"), "{text}");
        }
    }

    #[test]
    fn a_certificate_for_another_name_gives_a_fixed_text() {
        let expected = ServerName::try_from("fake-1.example.com").unwrap();
        let context = CertificateError::NotValidForNameContext { expected, presented: vec!["DnsName(\"fake-2.example.com\")".into()] };
        // (error of the handshake, its text)
        let rows = [
            (context, "alerts.webhook_url: the certificate of the server is for another host name"),
            (CertificateError::NotValidForName, "alerts.webhook_url: the certificate of the server is for another host name"),
            (CertificateError::UnknownIssuer, "invalid peer certificate: UnknownIssuer"),
        ];
        for (cause, want) in rows {
            let e = std::io::Error::new(std::io::ErrorKind::InvalidData, Error::InvalidCertificate(cause));
            let text = all_forms(&handshake_error(e));
            assert!(text.starts_with(want) && !text.contains("fake"), "want {want}: {text}");
        }
    }
}
