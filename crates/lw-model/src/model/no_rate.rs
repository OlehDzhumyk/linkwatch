//! Why a WAN rate of the router is absent in a poll (task 0833).

use serde::{Deserialize, Serialize};

/// Why one WAN rate of a [`RouterSample`](super::RouterSample) is absent. No cause says that the router or the
/// network is at fault: this host can make most of them too, and the text of the value says so.
///
/// Two causes can be true in one poll. The first one in the order of the values here is stored: first
/// `first_poll`, then a sleep of this host, then what the comparison lacks, then the time, then the totals themselves. There a cause that this
/// counter shows alone goes before `total_went_back`, which another counter can make. `too_fast` is the last one:
/// it needs a growth that nothing else puts in doubt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NoRateCause {
    /// The first poll with an answer since linkwatch started: there is nothing to compare.
    FirstPoll,
    /// This host slept during one of the two requests, or so long between them that more than 300 s passed.
    /// Windows does not show a sleep: there it is `long_gap` or `slow_answer`.
    HostSlept,
    /// The router answers at another address or port than before: another router, or the same one after a restart.
    NewAddress,
    /// Three or more polls in sequence failed before this one, so linkwatch looked for the router again. The
    /// router, the link or this host can make a poll fail.
    FailedPolls,
    /// No answer came to the request for this total in this poll. The router, the link or this host can be the
    /// cause.
    NoAnswer,
    /// An answer came in this poll, and it has no such total: the router does not offer the counter, it gave an
    /// error, or the answer was not complete.
    NoTotal,
    /// This poll has the total, and the last poll before it with an answer does not.
    NoTotalBefore,
    /// Less than 1 s between the two answers.
    ShortGap,
    /// More than 300 s between the two answers, and no sleep of this host explains it: a long pause between the
    /// polls, or failed polls.
    LongGap,
    /// One of the two answers took more than a fifth of the time between them. That needs a pause between the
    /// polls under 12 s; with 5 s it is an answer of more than 1.25 s. The router, the link or this host can make
    /// an answer slow.
    SlowAnswer,
    /// One of the two totals is 0, and one total of this counter was above 0: a router can answer 0 when it
    /// cannot read the counter. After a real start at 0 the second total above 0 has a rate again; a counter that
    /// stays 0 has none until it moves. A counter that was never above 0 has the rate 0.
    ZeroTotal,
    /// The total did not move from the 32-bit limit: the counter can have stopped there.
    AtLimit,
    /// One of the four totals went back, and it is not certain that this counter only had a 32-bit overflow. That
    /// is so too for a counter that comes back from 0 with a small total: it has `zero_total`, and the other three
    /// have this cause.
    TotalWentBack,
    /// The total grew faster than 10 Gbit/s, or than 2 million packets per second.
    TooFast,
    /// A cause of a newer version.
    #[serde(other)]
    Other,
}

/// The cause of each absent WAN rate of one poll. Each rate has a value in the record or a cause here, never both.
/// A cause that is absent: the rate is in the record, or an older version wrote the line, and then the cause is
/// not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct NoRates {
    /// Why `wan_rx_mbps` is absent. Absent: as the text of this type says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_mbps: Option<NoRateCause>,
    /// Why `wan_tx_mbps` is absent. Absent: as `rx_mbps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_mbps: Option<NoRateCause>,
    /// Why `wan_rx_pps` is absent. Absent: as `rx_mbps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_pps: Option<NoRateCause>,
    /// Why `wan_tx_pps` is absent. Absent: as `rx_mbps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_pps: Option<NoRateCause>,
}

impl NoRates {
    /// No rate has a cause: the line leaves the field out.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::NoRateCause::*;
    use super::*;
    use crate::model::RouterSample;
    use serde_json::json;

    /// The stored names never change, and a value of a newer version does not lose the line.
    #[test]
    fn each_cause_has_its_stored_name_and_an_unknown_one_reads_as_other() {
        let names = [
            (FirstPoll, "first_poll"),
            (HostSlept, "host_slept"),
            (NewAddress, "new_address"),
            (FailedPolls, "failed_polls"),
            (NoAnswer, "no_answer"),
            (NoTotal, "no_total"),
            (NoTotalBefore, "no_total_before"),
            (ShortGap, "short_gap"),
            (LongGap, "long_gap"),
            (SlowAnswer, "slow_answer"),
            (ZeroTotal, "zero_total"),
            (AtLimit, "at_limit"),
            (TotalWentBack, "total_went_back"),
            (TooFast, "too_fast"),
            (Other, "other"),
        ];
        for (cause, name) in names {
            assert_eq!(serde_json::to_value(cause).unwrap(), name);
            assert_eq!(serde_json::from_value::<NoRateCause>(json!(name)).unwrap(), cause);
        }
        let newer: RouterSample = serde_json::from_value(json!({"no_rate": {"rx_mbps": "planted", "a_new_key": 1}})).unwrap();
        assert_eq!(newer.no_rate, NoRates { rx_mbps: Some(Other), ..Default::default() });
    }

    /// A line of an older version has no cause, and a poll with four rates does not write the field.
    #[test]
    fn a_line_without_a_cause_stays_as_it_is() {
        let old = json!({"wan_rx_bytes": 5});
        let sample: RouterSample = serde_json::from_value(old.clone()).unwrap();
        assert!(sample.no_rate.is_empty());
        assert_eq!(serde_json::to_value(&sample).unwrap(), old);
    }

    /// The limit of the coordinator: 5 MB for one week with a poll each 15 s. A router without counters has four
    /// causes in each poll; no cause that comes back in each poll has a longer name than `slow_answer`.
    #[test]
    fn a_week_of_causes_is_under_5_mb() {
        let week = |cause: Option<NoRateCause>| {
            let no_rate = NoRates { rx_mbps: cause, tx_mbps: cause, rx_pps: cause, tx_pps: cause };
            let line = |no_rate| serde_json::to_string(&RouterSample { uptime_s: Some(1), no_rate, ..Default::default() }).unwrap().len();
            (line(no_rate) - line(NoRates::default())) * 7 * 24 * 3600 / 15
        };
        assert_eq!(week(None), 0, "a router with all four rates");
        assert_eq!(week(Some(NoTotal)), 3_790_080, "a router without counters");
        assert!(week(Some(SlowAnswer)) < 5_000_000);
    }
}
