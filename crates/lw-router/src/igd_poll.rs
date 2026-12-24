//! One poll of the UPnP services of a router: the SOAP actions, and what their answers say.

use super::counter_reset::Totals;
use super::{BadAnswer, HTTP_TIMEOUT, HttpUrl, IgdEndpoints, http_exchange, xml_tag_text};
use lw_model::RouterSample;

/// The answers to the SOAP actions of one poll.
struct Answers<'a> {
    base: &'a HttpUrl,
    /// One answer came, also one that is not usable.
    came: bool,
    /// The first error without an answer.
    silent: Option<anyhow::Error>,
}

impl Answers<'_> {
    async fn ask(&mut self, (svc, ctrl): &(String, String), action: &str) -> Option<String> {
        match soap_call(self.base, ctrl, svc, action).await {
            Ok(xml) => {
                self.came = true;
                return Some(xml);
            }
            Err(e) if e.is::<BadAnswer>() => self.came = true,
            Err(e) => self.silent = self.silent.take().or(Some(e)),
        }
        None
    }

    /// The number in the tag `New<name>` of the answer to `Get<name>`.
    async fn total(&mut self, svc: &(String, String), name: &str) -> Option<u64> {
        let xml = self.ask(svc, &format!("Get{name}")).await?;
        xml_number(&xml, &format!("New{name}"))
    }

    /// The error of a poll without one value.
    fn no_value(self) -> anyhow::Error {
        let base = self.base.base_string();
        match self.silent {
            Some(e) if !self.came => e.context(format!("no UPnP SOAP action succeeded on {base}")),
            _ => BadAnswer(format!("no UPnP SOAP answer with a value from {base}")).into(),
        }
    }
}

fn xml_number(xml: &str, tag: &str) -> Option<u64> {
    xml_tag_text(xml, tag)?.parse().ok()
}

/// One poll. It is an error when no value parsed: a page with another content is no read (task 0667).
pub(crate) async fn poll_endpoints(eps: &IgdEndpoints) -> anyhow::Result<RouterSample> {
    let mut sample = RouterSample { source: Some("upnp_igd".into()), model: eps.model.clone(), ..Default::default() };
    let mut answers = Answers { base: &eps.base, came: false, silent: None };

    if let Some(svc) = &eps.wan_common {
        if let Some(xml) = answers.ask(svc, "GetCommonLinkProperties").await {
            let mbps = |tag| xml_number(&xml, tag).filter(|&v| v > 0).map(|v| v as f64 / 1e6);
            sample.wan_access = xml_tag_text(&xml, "NewWANAccessType");
            sample.phy_status = xml_tag_text(&xml, "NewPhysicalLinkStatus");
            sample.link_down_mbps = mbps("NewLayer1DownstreamMaxBitRate");
            sample.link_up_mbps = mbps("NewLayer1UpstreamMaxBitRate");
        }
        sample.wan_rx_bytes = answers.total(svc, "TotalBytesReceived").await;
        sample.wan_tx_bytes = answers.total(svc, "TotalBytesSent").await;
        sample.wan_rx_pkts = answers.total(svc, "TotalPacketsReceived").await;
        sample.wan_tx_pkts = answers.total(svc, "TotalPacketsSent").await;
    }

    let mut no_error = false;
    if let Some(svc) = &eps.wan_conn
        && let Some(xml) = answers.ask(svc, "GetStatusInfo").await
    {
        sample.wan_status = xml_tag_text(&xml, "NewConnectionStatus");
        sample.last_error = xml_tag_text(&xml, "NewLastConnectionError");
        no_error = sample.last_error.take_if(|e| e.eq_ignore_ascii_case("ERROR_NONE")).is_some();
        sample.uptime_s = xml_number(&xml, "NewUptime");
    }

    let texts = [&sample.wan_access, &sample.phy_status, &sample.wan_status, &sample.last_error];
    let read = no_error
        || texts.into_iter().any(Option::is_some)
        || totals_of(&sample).iter().any(Option::is_some)
        || sample.uptime_s.is_some()
        || sample.link_down_mbps.or(sample.link_up_mbps).is_some();
    if !read {
        return Err(answers.no_value());
    }
    Ok(sample)
}

/// The totals that the rates and `counter_reset` come from: each of them is in the stored sample.
pub(crate) fn totals_of(sample: &RouterSample) -> Totals {
    [sample.wan_rx_bytes, sample.wan_tx_bytes, sample.wan_rx_pkts, sample.wan_tx_pkts]
}

async fn soap_call(base: &HttpUrl, control_path: &str, service_type: &str, action: &str) -> anyhow::Result<String> {
    let target = base.with_path(control_path);
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:{action} xmlns:u=\"{service_type}\"/></s:Body></s:Envelope>"
    );
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{service_type}#{action}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        target.path,
        target.host,
        target.port,
        body.len()
    );
    http_exchange(&target, req.as_bytes(), HTTP_TIMEOUT).await
}
