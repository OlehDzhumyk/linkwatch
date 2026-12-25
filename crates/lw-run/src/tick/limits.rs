//! Thresholds of the tick loop, each with its reason.

use lw_sense::budget::Bound;
use std::time::Duration;

/// An RTT above the probe timeout marks the tick `overrun` only when it is above the timeout by
/// this margin: the larger of [`RTT_OVER_TIMEOUT_MIN_MS`] and [`RTT_OVER_TIMEOUT_FRAC`] of the
/// timeout. Timers and the read of the answer can end a little after the timeout on a responsive
/// host (900.4 ms for 900 ms); a host stall adds hundreds of milliseconds.
pub(super) const RTT_OVER_TIMEOUT_MIN_MS: f64 = 50.0;
pub(super) const RTT_OVER_TIMEOUT_FRAC: f64 = 0.05;

/// A suspend (boot clock ahead of the monotonic clock) or a wall clock step is reported when the
/// clocks differ by more than this many seconds over one tick. NTP slews the wall clock by at most
/// 0.5 ms per second, so a larger difference is a step or a suspend; a smaller one is no event.
pub(super) const CLOCK_STEP_S: f64 = 2.0;

/// The onset goes to retention until this long after the outage ends (ADR 0013 D2 rule 4): the
/// incident bundle closes and is written then (task 0427: close plus 60 s).
pub(super) const OPEN_INCIDENT_AFTER: chrono::TimeDelta = chrono::TimeDelta::seconds(60);

/// Task 0668: an echo waits for its answer this much longer than its time limit. An answer is seldom later: the queue of a
/// slow line or a radio link holds a packet for seconds, not for ten.
pub(super) const LATE_WINDOW: Duration = Duration::from_secs(3);
/// At most this many sockets of the program wait for a late answer. A path without any answer sends 9 echoes per second
/// (the gateway, the hop, 3 targets, and 4 over IPv6). The waits of a tick end just after those of the third tick after it
/// start, so 36 wait: one such path fits, and two do not. More targets or a shorter tick need more. The echoes over the
/// bound are counted ([`super::late::LATE_UNWATCHED`]). A larger bound would take from the file limit.
pub(super) const LATE_SOCKETS: usize = 64;
/// A new TTL is stored after this many equal values in sequence: a provider with two routes gives two values in turn.
pub(super) const TTL_EQUAL: u32 = 3;
/// The bound of the echo events of one path: a minute with a late answer in each second is stored whole, then a sample of
/// it: at most 8700 events in a day.
pub(super) const ECHO_EVENTS: Bound = Bound { burst: 60, refill_ns: 10_000_000_000, report_ns: 60_000_000_000 };

/// Task 0226 (docs/design/path-trace.md §2): a path is traced when it fails beyond the router for
/// this many instant ticks in a row: one tick of loss is noise, 3 s is an outage worth a trace.
pub(crate) const TRACE_TRIGGER_TICKS: u32 = 3;
/// At most one trace per path in this many seconds (any trigger): a flapping outage gives no
/// trace storm, and the ICMP rate limits of the routers on the way are not hit.
pub(crate) const TRACE_MIN_GAP_S: i64 = 300;
/// At most this many traces per path per UTC day: 96 x 36 packets = 3456 small packets.
pub(crate) const TRACE_MAX_PER_DAY: u32 = 96;
/// One baseline trace per path in this many seconds while the path is `ok`: the normal route.
pub(crate) const TRACE_BASELINE_S: i64 = 3600;
/// The first baseline trace and the first PMTU probe this long after `deep` starts: the run
/// settles first.
pub(crate) const TRACE_BASELINE_FIRST_S: i64 = 60;
/// Requests waiting for the trace task; a full queue drops the request (the tick loop never waits).
pub(crate) const TRACE_QUEUE: usize = 4;
