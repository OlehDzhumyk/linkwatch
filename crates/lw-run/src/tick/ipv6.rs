//! The IPv6 round of one path in one tick (task 0462, ADR 0012 addendum): collect only. No verdict,
//! episode or incident reads what it records.

use super::*;
use lw_sense::probe::v6::Round6;
use std::future::Future;

/// Runs the IPv4 probes `v4` and the IPv6 round `v6` of one path side by side. The IPv6 round gets
/// at most `limit` (`probe::v6::round_limit` of the probe timeout); over it, it is "not measured"
/// (ADR 0012 rule 5). So a stalled IPv6 probe never holds the IPv4 sample longer than that.
#[cfg_attr(not(test), expect(dead_code, reason = "red commit: the tick wiring comes next"))]
pub(super) async fn beside_v4<A>(
    v4: impl Future<Output = A>,
    v6: impl Future<Output = Option<Round6>>,
    limit: Duration,
) -> (A, Option<Round6>) {
    let _ = limit;
    tokio::join!(v4, v6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_sense::probe::v6::round_limit;

    /// Task 0462 reject 3: an IPv6 round that never ends (a stalled target) gives the IPv4 sample
    /// at the round limit, with the IPv6 part "not measured".
    #[tokio::test(start_paused = true)]
    async fn a_stalled_ipv6_round_never_holds_the_ipv4_sample() {
        let limit = round_limit(Duration::from_millis(900));
        let joined = beside_v4(std::future::ready("ipv4 sample"), std::future::pending::<Option<Round6>>(), limit);
        // Virtual time: the guard is the limit and 1 ms.
        let r = tokio::time::timeout(limit + Duration::from_millis(1), joined).await;
        assert_eq!(r, Ok(("ipv4 sample", None)), "the IPv4 sample on time, IPv6 not measured");
    }
}
