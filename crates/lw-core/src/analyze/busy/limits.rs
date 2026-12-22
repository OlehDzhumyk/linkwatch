//! Every limit of the busy channel rules, with its reason (ADR 0025). The table in task 0636 has the
//! result of other values on recorded sessions. None of the values comes from one of them.

use crate::analyze::limits::{ANOMALY_MIN_MINUTES, BUSY_ANOMALY_FLOOR_PCT};

/// The usual level of a channel needs this many minutes with a reading: the same half hour as the
/// anomalies, so the report has one meaning of "usual".
pub(super) const USUAL_MIN_MINUTES: usize = ANOMALY_MIN_MINUTES;
/// A minute below this share (%) never starts a busy time: the floor of the busy anomalies and of
/// the live watch (`lw-run`, `busy_channel::limits::BUSY_PCT`), so no two parts of the program
/// disagree about "busy".
pub(super) const RAISED_FLOOR_PCT: f64 = BUSY_ANOMALY_FLOOR_PCT;
/// ... and it must be this many times the usual level. Two: the load that came is then as large as
/// all the usual load. From a usual level of 35 % this is the fixed limit
/// (`lw_model::limits::BUSY_CONGESTED_PCT`), so the two rules meet without a hole.
/// Engineering estimate.
pub(super) const RAISED_RATIO: f64 = 2.0;
/// A busy time goes on while its minutes stay above this part of the way from the usual level to
/// the start limit. Half, as the calm limit of the live watch: a load that moves around the start
/// limit is one busy time and not many. Engineering estimate.
pub(super) const STAY_PART: f64 = 0.5;
/// A busy time has at least this length (minutes). A page, a photo upload or a scan of a neighbour
/// ends in a minute or two and explains nothing about the time around it. Engineering estimate.
pub(super) const RAISED_MIN_MINUTES: i64 = 5;
/// Two minutes with a reading belong to one busy time when they are at most this far apart: one
/// minute without a reading can be our own speed test. A longer hole says nothing about the channel.
/// Engineering estimate.
pub(super) const HOLE_MINUTES: i64 = 2;
/// ... or this many survey periods, when the survey is slower than that (as `RUN_PERIODS` of the live
/// watch).
pub(super) const HOLE_READINGS: i64 = 3;
/// An outage is in a busy time when this part of it, with the window on each side, is. Half: the
/// channel was then busy for most of the time that the outage is judged by. Engineering estimate.
pub(super) const OUTAGE_PART: f64 = 0.5;

/// Own traffic (bytes/s, 1 Mbit/s) from which the load on the air is ours. A stall below it came from
/// other senders. At a slow Wi-Fi rate of 20 Mbit/s it holds the air for about 5 % of the time, far
/// below the floor of a busy time. Engineering estimate.
pub(super) const OWN_LOAD_BPS: f64 = 125_000.0;
/// The own traffic is a mean over this time (s): the default survey period, so one packet burst of a
/// tick does not remove a reading.
pub(super) const OWN_LOAD_BUCKET_S: i64 = 10;

/// A stall counts as airtime congestion on a channel that is busy at least this much (%) ...
pub(super) const STALL_BUSY_PCT: f64 = 55.0;
/// ... within this many seconds of the stall.
pub(super) const STALL_WINDOW_S: i64 = 30;

/// A short peak needs this many points above the median (and at least [`PEAK_MIN_PCT`]) for a note.
/// Engineering estimate: a short burst of other traffic is normal; this much is interference.
pub(super) const PEAK_JUMP_PCT: f64 = 25.0;
/// A short peak below this share never gets a note.
pub(super) const PEAK_MIN_PCT: f64 = 60.0;

/// A busy time is a session finding only with this many outages (or stalls) in it. One or two can
/// fall in it by chance (as `AIRTIME_MIN_STALLS`). Engineering estimate.
pub(super) const HARM_MIN_EVENTS: u32 = 3;
/// ... and with this many times the failed share of the other time: else the path fails as often on a
/// calm channel, and the load is no reason. Engineering estimate.
pub(super) const HARM_RATIO: f64 = 2.0;
/// The finding names the signal too when it was this much (dB) weaker than in the other time. 3 dB is
/// half of the received power; the medians of two calm times differ less.
pub(super) const SIGNAL_WEAKER_DB: f64 = 3.0;
/// The report names at most this many busy times of a path, and then the number of the others: a long
/// session with a busy evening each day stays readable.
pub(super) const TIMES_SHOWN: usize = 3;
