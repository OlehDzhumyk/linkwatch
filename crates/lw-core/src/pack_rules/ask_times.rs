//! The times that the ISP, router and DNS asks of a pack may quote, and which paths saw the
//! outages beyond the router (task 0369). The pack formats the times and cuts the lists.

use crate::analyze::Episode;
use crate::model::Verdict;

/// Which paths saw the outages beyond the router that the ISP ask covers. No default: "every
/// path" is the strong claim, so [`AskTimes::from_episodes`] decides it from the episodes.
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

/// The times of the episodes that the asks can quote, newest first, by the layer they blame.
/// `internet_problem` episodes are not here: the ISP hop answered, so the ISP ask has nothing to
/// send to the access line.
#[derive(Debug, Clone, PartialEq)]
pub struct AskTimes<T> {
    line: Vec<T>,
    upstream: Vec<T>,
    router: Vec<T>,
    dns: Vec<T>,
    /// Which paths saw the quoted outages beyond the router.
    pub paths: OutagePaths,
}

impl<T> AskTimes<T> {
    /// `eps`: every episode of the pack with its time, newest first, not only the rows of the
    /// table: an episode that is not a row still has to be quoted. Inconclusive episodes are not
    /// quoted (they never reach an ask).
    pub fn from_episodes<'a>(eps: impl IntoIterator<Item = (&'a Episode, T)>) -> Self {
        let mut out = Self { line: vec![], upstream: vec![], router: vec![], dns: vec![], paths: OutagePaths::Every };
        let (mut one, mut more) = (false, false);
        for (ep, time) in eps.into_iter().filter(|(ep, _)| !ep.is_inconclusive()) {
            if ep.cause.is_beyond_router() {
                if ep.is_one_path_beyond_router() { one = true } else { more = true }
            }
            let list = match ep.cause {
                Verdict::LineProblem => &mut out.line,
                Verdict::UpstreamProblem => &mut out.upstream,
                Verdict::RouterProblem => &mut out.router,
                Verdict::Dns => &mut out.dns,
                _ => continue,
            };
            list.push(time);
        }
        // "On the one monitored path" only when each outage came from one path alone, "every
        // path" only when none did.
        out.paths = match (one, more) {
            (false, _) => OutagePaths::Every,
            (true, false) => OutagePaths::One,
            (true, true) => OutagePaths::Partly,
        };
        out
    }

    /// The times the router ask may quote.
    #[must_use]
    pub fn router(&self) -> &[T] {
        &self.router
    }

    /// The times the DNS ask may quote.
    #[must_use]
    pub fn dns(&self) -> &[T] {
        &self.dns
    }

    /// Whether some episode saw the ISP hop down: only then may the ISP ask name the access line,
    /// because only then it has a time to quote.
    #[must_use]
    pub fn names_line(&self) -> bool {
        !self.line.is_empty()
    }

    /// The times the ISP ask may quote. When it names the access line ([`Self::names_line`]),
    /// only the `line_problem` times, where the hop was seen down; otherwise the
    /// `upstream_problem` times, with the neutral "beyond the router" text (ADR 0009).
    #[must_use]
    pub fn isp(&self) -> &[T] {
        if self.names_line() { &self.line } else { &self.upstream }
    }
}
