//! The host of an `https://` webhook in the TLS handshake. An error names the key
//! `alerts.webhook_url`, not its value.

use rustls::pki_types::ServerName;
use rustls::{CertificateError, Error};
use tokio::io::{AsyncRead, AsyncWrite};

/// The name for the handshake. `parse_webhook_url` takes more hosts than TLS does.
pub(crate) fn server_name(host: &str) -> anyhow::Result<ServerName<'static>> {
    ServerName::try_from(host.to_owned())
        .map_err(|_| anyhow::anyhow!("alerts.webhook_url: the host is not valid for https:// (write a DNS name or an IP address)"))
}

/// The TLS handshake of a push over `io`.
pub(crate) async fn handshake<S: AsyncRead + AsyncWrite + Unpin>(
    name: ServerName<'static>,
    io: S,
) -> anyhow::Result<impl AsyncRead + AsyncWrite + Unpin> {
    crate::tls::connector()?.connect(name, io).await.map_err(handshake_error)
}

/// The error of a handshake. The rustls text of a wrong name holds the host and the names of the
/// certificate, so it has a fixed text; the other texts of rustls hold no name.
fn handshake_error(e: std::io::Error) -> anyhow::Error {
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
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use tokio::io::ReadBuf;

    /// A connection that takes each byte and whose first read fails with this certificate error.
    struct Refused(CertificateError);

    impl AsyncRead for Refused {
        fn poll_read(self: Pin<&mut Self>, _: &mut Context<'_>, _: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
            let e = Error::InvalidCertificate(self.0.clone());
            Poll::Ready(Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
        }
    }

    impl AsyncWrite for Refused {
        fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
            Poll::Ready(Ok(buf.len()))
        }
        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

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

    /// Through `handshake`, the function of the send path.
    #[tokio::test]
    async fn a_certificate_for_another_name_gives_a_fixed_text() {
        let expected = ServerName::try_from("fake-1.example.com").unwrap();
        let context = CertificateError::NotValidForNameContext { expected, presented: vec!["DnsName(\"fake-2.example.com\")".into()] };
        // (error of the handshake, its text)
        let rows = [
            (context, "alerts.webhook_url: the certificate of the server is for another host name"),
            (CertificateError::NotValidForName, "alerts.webhook_url: the certificate of the server is for another host name"),
            (CertificateError::UnknownIssuer, "invalid peer certificate: UnknownIssuer"),
        ];
        for (cause, want) in rows {
            let name = server_name("fake-1.example.com").unwrap();
            let text = all_forms(&handshake(name, Refused(cause)).await.map(|_| ()).unwrap_err());
            assert!(text.starts_with(want) && !text.contains("fake"), "want {want}: {text}");
        }
    }
}
