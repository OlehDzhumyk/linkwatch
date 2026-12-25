//! Did the router set its WAN counters back? (task 0667, F1)
//!
//! A total that went back has two causes: a 32-bit counter started again at 0 (overflow), or the router
//! cleared it (restart, new firmware, a button). Only the second one breaks the volume of a day. The mark says
//! "yes" or "no" only when it is certain; the raw totals are in the record, so a reader can judge the rest.
//! The rates follow the same rule ([`ResetWatch::doubts`], task 0826). Two assumptions: a reset clears all four
//! totals (one that clears only some of them can give a false mark and a false rate), and a 32-bit counter starts
//! again at 2^32 (one that does it at 2^31 can give a false rate).
//!
//! A total of 0 proves nothing (task 0829): some routers answer 0 when they cannot read the interface, and one
//! that restarted answers 0 too. The comparison goes on with the total before it.

use super::limits::{MAX_BYTE_RATE, MAX_PKT_RATE};
use super::poll_time::PollTime;
use lw_model::NoRateCause;
use std::time::Duration;

/// The totals of one poll: received and sent bytes, received and sent packets.
pub(crate) type Totals = [Option<u64>; 4];

/// The fastest that each counter of [`Totals`] can grow in one second: as the rates of the poller. A total that
/// no line can reach from 0 since the last poll was not cleared; a smaller one says nothing, also when it grew.
pub(crate) const MAX_RATES: [f64; 4] = [MAX_BYTE_RATE, MAX_BYTE_RATE, MAX_PKT_RATE, MAX_PKT_RATE];

const U32_SPAN: u64 = 1 << 32;

/// A total, and the start of its poll on the clock that counts the sleep of the host.
#[derive(Debug, Clone, Copy)]
struct Seen {
    total: u64,
    since: Duration,
}

/// What two totals of one counter say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// It grew, and nothing counts from 0 to there in this time.
    Forward,
    /// It went back, and no overflow does that.
    Reset,
    /// It went back by less than its half. It can be a router that adds up its ports in another order, so it is
    /// never a certain overflow.
    SmallBack,
    /// It went back by more: a reset or an overflow, also when it is near 0 now. Two counters that go back do not
    /// change this: under load both can have an overflow between two polls.
    Back,
    /// It is 0 for the first time after a larger total: a reset, or a read that failed in the router.
    Zero,
}

/// The last totals of the router. They outlive failed polls: a router that restarts does not answer for
/// some polls, and that is the time of the reset.
#[derive(Debug, Default)]
pub(crate) struct ResetWatch {
    host: String,
    counters: [Counter; 4],
    doubts: [Option<NoRateCause>; 4],
}

/// What the watch knows of one counter.
#[derive(Debug, Clone, Copy, Default)]
struct Counter {
    /// The last total. A 0 does not take the place of a larger one.
    last: Option<Seen>,
    /// The last answer was 0.
    at_zero: bool,
    /// One total was above 0. Without it, 0 and 0 again is a counter without growth.
    was_above_zero: bool,
    /// The answer before the last one was a 0 that proves nothing, so the growth from it is not known.
    after_zero: bool,
}

impl Counter {
    /// Notes the answer of a poll. The result is the step from the total before it.
    fn note(&mut self, total: Option<u64>, max_rate: f64, time: PollTime) -> Option<Step> {
        let was_at_zero = std::mem::replace(&mut self.at_zero, total == Some(0));
        self.was_above_zero |= total.is_some_and(|total| total > 0);
        self.after_zero = self.was_above_zero && was_at_zero;
        if self.at_zero && self.last.is_some_and(|last| last.total > 0) {
            return (!was_at_zero).then_some(Step::Zero);
        }
        // An absent total forgets the one before: the reset can be in this poll, and the next total would
        // show it a second time.
        let before = std::mem::replace(&mut self.last, total.map(|total| Seen { total, since: time.start.real }));
        // From the start of that poll to the end of this one: the longest time that the totals can be apart,
        // also when the host slept in a poll.
        before.zip(total).and_then(|(before, now)| step(before.total, now, max_rate * gap(before.since, time)))
    }
}

impl ResetWatch {
    /// Notes the totals of a poll that `host` answered. The result is `RouterSample::counter_reset`.
    pub(crate) fn note(&mut self, host: &str, totals: Totals, time: PollTime) -> Option<bool> {
        if self.host != host {
            *self = Self { host: host.to_string(), ..Self::default() };
        }
        let mut steps = [None; 4];
        for (((counter, total), max_rate), step_of) in self.counters.iter_mut().zip(totals).zip(MAX_RATES).zip(&mut steps) {
            *step_of = counter.note(total, max_rate, time);
        }
        let mark = verdict(&steps);
        if mark == Some(true) {
            // This reset cleared a counter that is at 0 now too: its next total must not show it a second time.
            self.counters.iter_mut().filter(|counter| counter.at_zero).for_each(|counter| counter.last = None);
        }
        let known = certain(&steps, self.counters.map(|counter| counter.after_zero), mark);
        // A cause of this counter before one that another counter can make.
        self.doubts = std::array::from_fn(|i| {
            let zero = self.counters[i].after_zero || steps[i] == Some(Step::Zero);
            if zero { Some(NoRateCause::ZeroTotal) } else { (!known[i]).then_some(NoRateCause::TotalWentBack) }
        });
        mark
    }

    /// For each counter: why the growth between the last two totals is not certain, so it gives no rate. None: it
    /// is certain. Without a total that went back it is. With one, a reset can have cleared all counters, also one that grew after it.
    /// A total of 0 gives no rate, also in the next poll. So a router that really starts at 0 has a rate again
    /// from its second total above 0. A counter that was never above 0 has the rate 0.
    pub(crate) fn doubts(&self) -> [Option<NoRateCause>; 4] {
        self.doubts
    }
}

fn gap(since: Duration, time: PollTime) -> f64 {
    time.end.real.saturating_sub(since).as_secs_f64()
}

/// `reach`: the most that the counter can grow between the two totals. None: the counter says nothing. It
/// stands at its limit, it did not move (0 stays 0 after a reset too), or it can have grown to its new value
/// from 0.
fn step(before: u64, now: u64, reach: f64) -> Option<Step> {
    let at_limit = super::is_clamped(before);
    if now >= before {
        let from_zero = now as f64 <= reach;
        return (!at_limit && now > before && !from_zero).then_some(Step::Forward);
    }
    // A small step back is no reset: a router can add up its ports in another order.
    if now > before / 2 {
        return Some(Step::SmallBack);
    }
    let overflow_possible = !at_limit && before < U32_SPAN && (U32_SPAN - before + now) as f64 <= reach;
    Some(if overflow_possible { Step::Back } else { Step::Reset })
}

fn verdict(steps: &[Option<Step>; 4]) -> Option<bool> {
    if steps.contains(&Some(Step::Reset)) {
        return Some(true);
    }
    // A reset clears every counter: one that went on says that the others had an overflow.
    steps.contains(&Some(Step::Forward)).then_some(false)
}

/// For [`ResetWatch::doubts`]; `mark` is the verdict of `steps`. `after_zero`: the counter was 0 in the poll
/// before, so its step goes over that 0. It says nothing new about the last interval: the 0 took the rates of the
/// others already (task 0834).
fn certain(steps: &[Option<Step>; 4], after_zero: [bool; 4], mark: Option<bool>) -> [bool; 4] {
    let went_back = |step: &Step| match step {
        Step::Forward => false,
        Step::Reset | Step::SmallBack | Step::Back | Step::Zero => true,
    };
    if !steps.iter().zip(after_zero).any(|(step, after_zero)| !after_zero && step.as_ref().is_some_and(went_back)) {
        return [true; 4];
    }
    // The poll asks for the totals one after the other. A counter that went on says nothing about a reset after
    // its answer, so it is a proof only for itself and for the totals before it.
    let proof = steps.iter().rposition(|step| *step == Some(Step::Forward)).filter(|_| mark == Some(false));
    let known = |step: Option<Step>| match step {
        Some(Step::Reset | Step::SmallBack | Step::Zero) => false,
        Some(Step::Forward | Step::Back) | None => true,
    };
    std::array::from_fn(|i| proof.is_some_and(|proof| i <= proof) && known(steps[i]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poll_time::Now;

    const GB: u64 = 1_000_000_000;
    const TOP: u64 = u32::MAX as u64;

    /// A poll that takes no time, `awake_s` awake and `asleep_s` asleep after the start.
    fn at(awake_s: u64, asleep_s: u64) -> PollTime {
        let now = Now { real: Duration::from_secs(1000 + awake_s + asleep_s), awake: Duration::from_secs(awake_s) };
        PollTime { start: now, end: now }
    }

    /// The mark of the second of two polls, `awake_s` and `asleep_s` apart.
    fn mark(before: Totals, after: Totals, awake_s: u64, asleep_s: u64) -> Option<bool> {
        let mut w = ResetWatch::default();
        assert_eq!(w.note("r", before, at(0, 0)), None, "the first poll compares nothing");
        w.note("r", after, at(awake_s, asleep_s))
    }

    #[test]
    fn a_reset_an_overflow_and_an_equal_counter_have_their_own_mark() {
        const MANY: u64 = 50_000_000;
        let b = |rx: u64, tx: u64| [Some(rx), Some(tx), None, None];
        let all = |rx, tx, rp, tp| [Some(rx), Some(tx), Some(rp), Some(tp)];
        let rows = [
            ("growth that no line makes from 0 in 15 s", b(90 * GB, GB), b(91 * GB, GB + 1), Some(false)),
            ("growth that can start at 0: not certain", b(GB, GB), b(2 * GB, GB + 1), None),
            ("the same totals: not certain", b(90 * GB, GB), b(90 * GB, GB), None),
            ("an overflow, and packets went on", all(TOP - 99, GB, MANY, MANY), all(900, GB + 5, MANY + 9, MANY + 9), Some(false)),
            ("an overflow, and the other can start at 0", b(TOP - 99, GB), b(900, GB + 5), None),
            ("both bytes near 0, the packets always 0: not certain", all(3 * GB, GB, 0, 0), all(5000, 4000, 0, 0), None),
            ("two overflows", b(TOP - 99, TOP - 99), b(9000, 9000), None),
            (
                "two overflows, few packets",
                all(TOP - 99, TOP - 99, MANY / 10, MANY / 10),
                all(9000, 9000, MANY / 10 + 20, MANY / 10 + 20),
                None,
            ),
            ("a reset; the sent bytes were small before", b(3 * GB, 1000), b(5000, 4000), None),
            ("a reset; the packets are above their small old value", all(3 * GB, GB, 7, 9), all(5000, 4000, 40, 30), None),
            ("a 64-bit counter that went back", b(90 * GB, 9 * GB), b(5000, 4000), Some(true)),
            ("both 32-bit byte counters start at 0: not certain", b(3 * GB, GB), b(5000, 4000), None),
            ("one 32-bit counter is alone: not certain", [Some(3 * GB), None, None, None], [Some(5000), None, None, None], None),
            ("two overflows under load, not near 0: not certain", b(3 * GB, 3 * GB), b(GB, GB), None),
            ("packets cannot overflow in 15 s from there", all(3 * GB, GB, 2_000_000, 1_000_000), all(9 * GB, GB, 100, 90), Some(true)),
            ("a small step back is no reset", b(90 * GB, 9 * GB), b(90 * GB - 7, 9 * GB - 7), None),
            ("a counter at its limit says nothing", b(TOP, TOP), b(TOP, TOP), None),
            ("a counter that leaves its limit was cleared", b(TOP, TOP), b(700, 800), Some(true)),
            ("no totals", [None; 4], [None; 4], None),
        ];
        for (case, before, after, want) in rows {
            assert_eq!(mark(before, after, 15, 0), want, "{case}");
        }
    }

    /// H7: the router counts on while the host sleeps.
    #[test]
    fn a_night_of_sleep_leaves_time_for_an_overflow_of_the_packets() {
        let (before, after) = ([None, None, Some(2_000_000_000), None], [None, None, Some(900_000_000), None]);
        assert_eq!(mark(before, after, 15, 0), Some(true));
        assert_eq!(mark(before, after, 15, 8 * 3600), None);
        // Growth too: in a night the packets reach this total from 0.
        let more = [None, None, Some(2_000_000_100), None];
        assert_eq!(mark(before, more, 15, 0), Some(false));
        assert_eq!(mark(before, more, 15, 8 * 3600), None);
    }

    /// Task 0824: the total is from before the sleep in its poll, and the packets count in that night.
    #[test]
    fn a_sleep_in_a_poll_leaves_time_for_an_overflow_too() {
        let mut w = ResetWatch::default();
        let packets = |n: u64| [None, None, Some(n), None];
        w.note("r", packets(2_000_000_000), PollTime { start: at(0, 0).start, end: at(1, 8 * 3600).end });
        assert_eq!(w.note("r", packets(900_000_000), at(16, 8 * 3600)), None);
        assert_eq!(w.note("r", packets(100), at(31, 8 * 3600)), Some(true), "the next poll is certain again");
    }

    /// Round 2, f2: a total that was absent in the poll of the reset does not give the same reset again.
    #[test]
    fn one_reset_is_marked_one_time_after_a_partial_answer() {
        let mut w = ResetWatch::default();
        let polls = [
            ([Some(90 * GB); 4], None),
            ([None, Some(4000), None, None], Some(true)),
            ([Some(5000), Some(4500), Some(40), Some(30)], None),
        ];
        for (i, (totals, want)) in (0..).zip(polls) {
            assert_eq!(w.note("r", totals, at(15 * i, 0)), want, "poll {i}");
        }
    }

    /// Task 0834: the mark "no reset" keeps the total before a 0. The other counter does not answer in the poll
    /// that shows the reset, so only this total can show it.
    #[test]
    fn a_counter_at_0_keeps_its_old_total_when_another_one_went_on() {
        let mut w = ResetWatch::default();
        let polls = [
            ([Some(90 * GB), Some(90 * GB), None, None], None),
            ([Some(0), Some(120 * GB), None, None], Some(false)),
            ([Some(5000), None, None, None], Some(true)),
        ];
        for (i, (totals, want)) in (0..).zip(polls) {
            assert_eq!(w.note("r", totals, at(15 * i, 0)), want, "poll {i}");
        }
    }

    /// Task 0834: 200,000,000 old packets have time for an overflow after 34 minutes at 0. The mark of a real
    /// reset then never comes.
    #[test]
    fn a_long_time_at_0_leaves_no_mark_of_a_real_reset() {
        let packets = |n: u64| [None, None, Some(n), None];
        for (secs, want) in [(33 * 60, Some(true)), (35 * 60, None)] {
            let mut w = ResetWatch::default();
            w.note("r", packets(200_000_000), at(0, 0));
            assert_eq!(w.note("r", packets(0), at(15, 0)), None);
            assert_eq!(w.note("r", packets(40), at(secs, 0)), want, "{secs} s");
            assert_eq!(w.note("r", packets(100), at(secs + 15, 0)), None, "{secs} s");
        }
    }

    #[test]
    fn another_router_starts_a_new_comparison() {
        let mut w = ResetWatch::default();
        w.note("a", [Some(90 * GB); 4], at(0, 0));
        assert_eq!(w.note("b", [Some(1); 4], at(0, 0)), None);
        assert_eq!(w.note("b", [Some(2); 4], at(0, 0)), Some(false));
    }

    const DESC: &str = "<root><device><modelName>GW</modelName><serviceList><service>\
        <serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType>\
        <controlURL>/c</controlURL></service></serviceList></device></root>";

    /// A router on loopback: it answers with the two byte totals, or with an error when there are none.
    async fn serve(l: tokio::net::TcpListener, totals: std::sync::Arc<std::sync::Mutex<Option<(u64, u64)>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut c, _)) = l.accept().await {
            let mut req = Vec::new();
            while !(req.starts_with(b"GET") && req.ends_with(b"\r\n\r\n")) && !req.ends_with(b"Envelope>") {
                let mut part = [0u8; 2048];
                match c.read(&mut part).await {
                    Ok(n) if n > 0 => req.extend(&part[..n]),
                    _ => break,
                }
            }
            let req = String::from_utf8_lossy(&req).into_owned();
            let now = *totals.lock().unwrap();
            let body = match now {
                Some(_) if req.starts_with("GET") => DESC.to_string(),
                Some((rx, _)) if req.contains("GetTotalBytesReceived") => format!("<NewTotalBytesReceived>{rx}</NewTotalBytesReceived>"),
                Some((_, tx)) if req.contains("GetTotalBytesSent") => format!("<NewTotalBytesSent>{tx}</NewTotalBytesSent>"),
                _ => String::new(),
            };
            let status = if body.is_empty() { "500 Error" } else { "200 OK" };
            let text = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let _ = c.write_all(text.as_bytes()).await;
        }
    }

    /// F1: the record has the totals as the router gave them. A router that restarts misses some polls: the
    /// first poll after them still says that the counters were set back.
    #[tokio::test]
    async fn a_poll_stores_the_totals_and_sees_a_reset_behind_failed_polls() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upnp_url = Some(format!("http://{}/desc.xml", l.local_addr().unwrap()));
        let totals = std::sync::Arc::new(std::sync::Mutex::new(None));
        tokio::spawn(serve(l, totals.clone()));
        let cfg = lw_config::Router { upnp_url, ..Default::default() };
        let mut poller = crate::Poller::new();
        let mut got = Vec::new();
        let answers = [Some((90 * GB, 9 * GB)), Some((91 * GB, 9 * GB)), None, None, None, None, Some((5000, 4000)), Some((6000, 4000))];
        for now in answers {
            *totals.lock().unwrap() = now;
            let sample = poller.poll(std::net::Ipv4Addr::LOCALHOST, &cfg).await.ok();
            got.push(sample.map(|s| (s.wan_rx_bytes.zip(s.wan_tx_bytes), s.counter_reset)));
        }
        let want = [None, Some(false), None, None, None, None, Some(true), None];
        let want: Vec<_> = answers.into_iter().zip(want).map(|(t, reset)| t.map(|t| (Some(t), reset))).collect();
        assert_eq!(got, want);
    }
}
