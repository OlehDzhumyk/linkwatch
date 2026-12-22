//! The host part of the RTT of several targets (`MultiResult.host_ms`, task 0641): collect only.

use super::{ProbeResult, classify};
use crate::model::host_ms_step;

/// How much less the median RTT of the answered probes `rs` is without the host part of each one.
/// `None` when one answered probe has no host part: the rest cannot speak for the median. `None` also
/// when no probe answered.
pub(super) fn of_targets(rs: &[ProbeResult]) -> Option<f64> {
    let answered = || rs.iter().filter_map(|r| r.rtt_ms.map(|rtt| (rtt, r.host_ms)));
    let network: Vec<f64> = answered().map(|(rtt, host)| Some(rtt - host?)).collect::<Option<_>>()?;
    let rtt = classify::median(answered().map(|(rtt, _)| rtt))?;
    Some(host_ms_step(rtt - classify::median(network)?))
}

#[cfg(test)]
mod tests {
    use super::super::multi;
    use super::*;

    fn probe(rtt_ms: f64, host_ms: Option<f64>) -> ProbeResult {
        ProbeResult { host_ms, ..ProbeResult::ok(rtt_ms) }
    }

    #[test]
    fn the_host_part_of_several_targets_is_the_difference_of_the_medians() {
        let lost = || ProbeResult::fail("timeout");
        let rows = [
            (
                "each probe waited 45 ms for the host",
                vec![probe(60.0, Some(45.0)), probe(65.0, Some(45.0)), probe(70.0, Some(45.0))],
                Some(45.0),
            ),
            // The medians are 20 and 17: without the host part another target is in the middle.
            ("the order changes", vec![probe(15.0, Some(0.0)), probe(20.0, Some(3.0)), probe(60.0, Some(40.0))], Some(3.0)),
            (
                "one slow read does not move the median",
                vec![probe(15.0, Some(0.1)), probe(16.0, Some(0.1)), probe(60.0, Some(40.0))],
                Some(0.1),
            ),
            ("one answered probe has no value", vec![probe(15.0, Some(0.1)), probe(16.0, None), probe(17.0, Some(0.1))], None),
            ("a lost probe needs no value", vec![probe(15.0, Some(0.25)), lost(), lost()], Some(0.25)),
            ("measured and below the step", vec![probe(15.0, Some(0.0))], Some(0.0)),
            ("no probe answered", vec![lost(), lost()], None),
            ("no probe was sent", vec![], None),
        ];
        for (case, rs, want) in rows {
            let m = multi(&rs);
            assert_eq!(m.host_ms, want, "{case}");
            let before: Vec<_> = rs.iter().map(|r| ProbeResult { host_ms: None, ..r.clone() }).collect();
            let before = multi(&before);
            assert_eq!((m.ok, m.of, m.rtt_ms), (before.ok, before.of, before.rtt_ms), "{case}: the result is the same");
        }
    }
}
