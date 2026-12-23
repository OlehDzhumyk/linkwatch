//! The evidence that the ISP, router and DNS asks of a pack quote, and which paths saw the
//! outages beyond the router (tasks 0369, 0176). The pack formats the times and cuts the lists.

use super::dns_causes::incident_cause;
use crate::analyze::attribution::NetworkCause;
use crate::analyze::{Episode, network_incidents};
use crate::model::Verdict;
use std::collections::BTreeSet;

/// Which paths saw the outages beyond the router that the ISP ask covers. No default: "every
/// path" is the strong claim, so [`AskTimes::from_sessions`] decides it from the episodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutagePaths {
    /// Every monitored path saw them together.
    Every,
    /// An outage came from one path alone (`Episode::is_one_path_beyond_router`): it did not hit
    /// "every path", and the router itself is not excluded (ADR 0010).
    One,
    /// Some came from one path alone and some did not: neither claim above holds for all of them.
    Partly,
}

/// The evidence of one ask: the network incidents of its layer, each with the times of its
/// episodes of that layer. It is never empty ([`AskEvidence::new`]), its count is the number of
/// incidents in it, and the times it shows are a slice of it. So an ask cannot claim an outage
/// without a time, or count one set and quote another (task 0176).
#[derive(Debug, Clone, PartialEq)]
pub struct AskEvidence<T> {
    /// The incident of each time (a number unique in the pack) and the time, newest first.
    times: Vec<(usize, T)>,
}

impl<T> AskEvidence<T> {
    /// `None` for an empty list.
    fn new(times: Vec<(usize, T)>) -> Option<Self> {
        (!times.is_empty()).then_some(Self { times })
    }

    /// How many incidents the evidence holds: the count the ask text says.
    #[must_use]
    pub fn incidents(&self) -> u32 {
        let ids: BTreeSet<usize> = self.times.iter().map(|(id, _)| *id).collect();
        u32::try_from(ids.len()).unwrap_or(u32::MAX)
    }

    /// The first `max` times, newest first: the times the ask shows.
    pub fn shown(&self, max: usize) -> impl Iterator<Item = &T> {
        self.times.iter().take(max).map(|(_, t)| t)
    }
}

/// The evidence of the asks, by the layer they blame. `internet_problem` incidents are not here:
/// the ISP hop answered, so the ISP ask has nothing to send to the access line.
#[derive(Debug, Clone, PartialEq)]
pub struct AskTimes<T> {
    line: Option<AskEvidence<T>>,
    upstream: Option<AskEvidence<T>>,
    router: Option<AskEvidence<T>>,
    /// The `dns` incidents without the cause `dns_router`: the resolver ask.
    dns: Option<AskEvidence<T>>,
    /// The `dns` incidents with the cause `dns_router`: the router DNS ask (review r1 f5).
    dns_router: Option<AskEvidence<T>>,
    /// Which paths saw the outages beyond the router.
    pub paths: OutagePaths,
}

/// One quoted episode of the pack: its session, its incident and the episode.
type Quoted<'a> = (usize, usize, &'a Episode);

impl<T> AskTimes<T> {
    /// `sessions`: the episodes of each session of the pack (sorted by start, as the report
    /// keeps them), all of them: the incidents are grouped over every episode, as the report
    /// counts them (`analyze::stages::incidents::groups`). An incident belongs to the ask of its
    /// cause (its longest network-caused episode); it quotes its network-caused episodes of that
    /// cause. A `dns` incident goes to the router DNS ask when its DNS cause is `dns_router`
    /// (`dns_causes::incident_cause`). Inconclusive episodes are never quoted. `time` gives the time of an episode of the
    /// session with that index.
    pub fn from_sessions<'a>(sessions: impl IntoIterator<Item = &'a [Episode]>, time: impl Fn(usize, &Episode) -> T) -> Self {
        let mut lists: [Vec<Quoted<'a>>; 5] = Default::default();
        let mut beyond: Vec<&Episode> = Vec::new();
        let mut id = 0;
        for (idx, eps) in sessions.into_iter().enumerate() {
            beyond.extend(eps.iter().filter(|e| e.is_network_caused() && e.cause.is_beyond_router()));
            for (cause, group) in network_incidents(eps) {
                let Some(slot) = slot_of(cause, group) else { continue };
                id += 1;
                lists[slot].extend(group.iter().filter(|e| e.is_network_caused() && e.cause == cause).map(|e| (idx, id, e)));
            }
        }
        let [line, upstream, router, dns, dns_router] = lists.map(|mut l| {
            l.sort_by(|a, b| b.2.time_order(a.2));
            AskEvidence::new(l.into_iter().map(|(idx, id, e)| (id, time(idx, e))).collect())
        });
        Self { line, upstream, router, dns, dns_router, paths: outage_paths(&beyond) }
    }

    /// The evidence of the router ask.
    #[must_use]
    pub fn router(&self) -> Option<&AskEvidence<T>> {
        self.router.as_ref()
    }

    /// The evidence of the resolver DNS ask: the `dns` incidents without the cause `dns_router`.
    #[must_use]
    pub fn dns(&self) -> Option<&AskEvidence<T>> {
        self.dns.as_ref()
    }

    /// The evidence of the router DNS ask: the `dns` incidents with the cause `dns_router`.
    #[must_use]
    pub fn dns_router(&self) -> Option<&AskEvidence<T>> {
        self.dns_router.as_ref()
    }

    /// The `line_problem` evidence: only with it may the ISP ask name the access line, because
    /// only then it has a time where the ISP hop was seen down.
    #[must_use]
    pub fn line(&self) -> Option<&AskEvidence<T>> {
        self.line.as_ref()
    }

    /// The evidence the ISP ask quotes. When it names the access line ([`Self::line`]), only
    /// the `line_problem` incidents; otherwise the `upstream_problem` ones, with the neutral
    /// "beyond the router" text (ADR 0009).
    #[must_use]
    pub fn isp(&self) -> Option<&AskEvidence<T>> {
        self.line.as_ref().or(self.upstream.as_ref())
    }

    /// The incidents beyond the router that the ISP ask covers: line and upstream.
    #[must_use]
    pub fn isp_incidents(&self) -> u32 {
        [&self.line, &self.upstream].into_iter().flatten().map(AskEvidence::incidents).sum()
    }
}

/// The list of the asks for the cause of an incident (`eps`: its episodes): line, upstream,
/// router, DNS resolver, DNS router.
fn slot_of(cause: Verdict, eps: &[Episode]) -> Option<usize> {
    match cause {
        Verdict::LineProblem => Some(0),
        Verdict::UpstreamProblem => Some(1),
        Verdict::RouterProblem => Some(2),
        Verdict::Dns if incident_cause(eps) == Some(NetworkCause::DnsRouter) => Some(4),
        Verdict::Dns => Some(3),
        // `RouterOrBeyond` proves no fault of the router and none of the provider: no ask quotes it.
        Verdict::RouterOrBeyond
        | Verdict::InternetProblem
        | Verdict::WifiProblem
        | Verdict::WiredProblem
        | Verdict::Mixed
        | Verdict::SinglePath
        | Verdict::AllOk
        | Verdict::Unknown => None,
    }
}

/// "On the one monitored path" only when each outage beyond the router came from one path alone,
/// "every path" only when none did.
fn outage_paths(beyond: &[&Episode]) -> OutagePaths {
    let one = beyond.iter().any(|e| e.is_one_path_beyond_router());
    let more = beyond.iter().any(|e| !e.is_one_path_beyond_router());
    match (one, more) {
        (false, _) => OutagePaths::Every,
        (true, false) => OutagePaths::One,
        (true, true) => OutagePaths::Partly,
    }
}
