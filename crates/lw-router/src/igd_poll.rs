//! One poll of the UPnP services of a router: the SOAP actions, and what their answers say.

use super::poll_time::{Now, PollTime};
use super::soap::{Action, Service};
use super::wan_rates::{Reading, Readings};
use super::{BadAnswer, HTTP_TIMEOUT, HttpUrl, IgdEndpoints, http_exchange, xml_tag_text};
use lw_model::{Audience, NoRateCause, RouterSample, mask_text};
use std::borrow::Cow;

/// The clock of a poll. A test gives its own.
pub(crate) type Clock = dyn Fn() -> Now + Send + Sync;

/// The action and the tag of each total, in the order of [`Readings`].
const TOTALS: [(Action, &str); 4] = [
    (Action::BytesReceived, "NewTotalBytesReceived"),
    (Action::BytesSent, "NewTotalBytesSent"),
    (Action::PacketsReceived, "NewTotalPacketsReceived"),
    (Action::PacketsSent, "NewTotalPacketsSent"),
];

/// The answers to the SOAP actions of one poll.
struct Answers<'a> {
    clock: &'a Clock,
    base: &'a HttpUrl,
    /// One answer came, also one that is not usable.
    came: bool,
    /// The first error without an answer.
    silent: Option<anyhow::Error>,
}

impl Answers<'_> {
    /// The answer, or why the total in it is not known.
    async fn ask(&mut self, service: &Service, action: Action) -> Result<String, NoRateCause> {
        match soap_call(self.base, service, action).await {
            Ok(xml) => {
                self.came = true;
                Ok(xml)
            }
            Err(e) if e.is::<BadAnswer>() => {
                self.came = true;
                Err(NoRateCause::NoTotal)
            }
            Err(e) => {
                self.silent = self.silent.take().or(Some(e));
                Err(NoRateCause::NoAnswer)
            }
        }
    }

    /// The number in `tag` of the answer to `action`, with the time of this one request.
    async fn total(&mut self, service: &Service, (action, tag): (Action, &str)) -> Reading {
        let start = (self.clock)();
        let answer = self.ask(service, action).await;
        let time = PollTime { start, end: (self.clock)() };
        let total = answer.and_then(|xml| xml_number(&xml, tag).ok_or(NoRateCause::NoTotal));
        Reading { total, time }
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
/// Each total of the readings is in the sample too.
pub(crate) async fn poll_endpoints(eps: &IgdEndpoints, clock: &Clock) -> anyhow::Result<(RouterSample, Readings)> {
    let mut sample =
        RouterSample { source: Some("upnp_igd".into()), model: eps.model.clone().filter(|text| no_address(text)), ..Default::default() };
    // A router without the service of the totals offers none of them.
    let now = clock();
    let mut readings: Readings = [Reading { total: Err(NoRateCause::NoTotal), time: PollTime { start: now, end: now } }; 4];
    let mut answers = Answers { clock, base: &eps.base, came: false, silent: None };

    if let Some(svc) = &eps.wan_common {
        if let Ok(xml) = answers.ask(svc, Action::LinkProperties).await {
            let mbps = |tag| xml_number(&xml, tag).filter(|&v| v > 0).map(|v| v as f64 / 1e6);
            sample.wan_access = state_text(&xml, "NewWANAccessType");
            sample.phy_status = state_text(&xml, "NewPhysicalLinkStatus");
            sample.link_down_mbps = mbps("NewLayer1DownstreamMaxBitRate");
            sample.link_up_mbps = mbps("NewLayer1UpstreamMaxBitRate");
        }
        for (reading, total) in readings.iter_mut().zip(TOTALS) {
            *reading = answers.total(svc, total).await;
        }
        [sample.wan_rx_bytes, sample.wan_tx_bytes, sample.wan_rx_pkts, sample.wan_tx_pkts] = readings.map(|r| r.total.ok());
    }

    let mut no_error = false;
    if let Some(svc) = &eps.wan_conn
        && let Ok(xml) = answers.ask(svc, Action::StatusInfo).await
    {
        sample.wan_status = state_text(&xml, "NewConnectionStatus");
        sample.last_error = state_text(&xml, "NewLastConnectionError");
        no_error = sample.last_error.take_if(|e| e.eq_ignore_ascii_case("ERROR_NONE")).is_some();
        sample.uptime_s = xml_number(&xml, "NewUptime");
    }

    let texts = [&sample.wan_access, &sample.phy_status, &sample.wan_status, &sample.last_error];
    let read = no_error
        || texts.into_iter().any(Option::is_some)
        || readings.iter().any(|r| r.total.is_ok())
        || sample.uptime_s.is_some()
        || sample.link_down_mbps.or(sample.link_up_mbps).is_some();
    if !read {
        return Err(answers.no_value());
    }
    Ok((sample, readings))
}

async fn soap_call(base: &HttpUrl, service: &Service, action: Action) -> anyhow::Result<String> {
    let (target, request) = action.request(base, service);
    http_exchange(&target, request.as_bytes(), HTTP_TIMEOUT).await
}

/// A state word of the router.
fn state_text(xml: &str, tag: &str) -> Option<String> {
    xml_tag_text(xml, tag).filter(|text| no_address(text))
}

/// A text of the router with an address in it must not reach the session: it can be the outside address of the home
/// (task 0687). `mask_text` says what an address is.
fn no_address(text: &str) -> bool {
    matches!(mask_text(text, Audience::Guest), Cow::Borrowed(_))
}
