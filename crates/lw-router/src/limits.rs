//! Limits of the router rates and of the reset mark, each with its reason.

use std::time::Duration;

/// 10 Gbit/s: no home connection is faster.
pub(crate) const MAX_BYTE_RATE: f64 = 10_000_000_000.0 / 8.0;

/// Packets per second: 10 Gbit/s in packets of 625 bytes.
pub(crate) const MAX_PKT_RATE: f64 = 2_000_000.0;

/// The shortest and the longest time between two totals that gives a rate, in seconds. A shorter time has a
/// large error; the mean of a longer one says nothing about the line now.
pub(crate) const RATE_WINDOW_S: std::ops::RangeInclusive<f64> = 1.0..=300.0;

/// The longest answer that gives a rate, as a part of the time between the two totals. If the router reads its
/// counter between the request and the answer, this is also the largest error of a rate. That is an assumption:
/// a router that caches its totals gives an older value, and the error is larger (32 % in a model with a cache
/// of 2 s and a pause of 15 s).
///
/// An answer comes in 3 s (`HTTP_TIMEOUT`) and the default pause between two polls is 15 s: with them no rate is
/// lost. A rate can be lost when the pause is under 12 s. With the shortest pause (5 s) that is an answer of more
/// than 1.25 s, when the rest of the poll is fast. The router, the link or this host can make an answer slow.
pub(crate) const ANSWER_SHARE_MAX: f64 = 0.2;

/// Two clocks give a sleep that is longer than this. It is above their drift in the longest time of a rate
/// (300 s at 500 ppm: 0.15 s), and no router restarts in it.
pub(crate) const SLEEP_MIN: Duration = Duration::from_secs(1);

/// The pause between two reads of NAT, the connection, the port rules and the IPv6 firewall. They change when a
/// person or a program changes them, not with the line.
pub(crate) const FACTS_EVERY: Duration = Duration::from_secs(3600);

/// The most requests for port rules in one read, so in one hour. A home has few rules, and a router that never ends
/// its list must not get more load.
pub(crate) const MAX_PORT_RULES: u32 = 64;

/// The time between the answer to one request for a rule and the next request. Each one is a new TCP connection, and
/// a small router must have time for its own work. The whole list costs at most 1.3 s more.
pub(crate) const RULE_GAP: Duration = Duration::from_millis(20);
