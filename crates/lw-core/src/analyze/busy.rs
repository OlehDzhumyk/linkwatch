//! The busy channel, in one place (task 0636, ADR 0025): when a Wi-Fi channel was much busier than
//! usual, and what follows from it for the cause and the blind of an outage (`attribution::busy`), the
//! note `c_busy`, the stalls and the session finding ([`finding`]).
//!
//! A *busy time* is measured against the usual level of the channel in the session. The fixed limits
//! stay for a channel that is always busy, and for a session too short to know a usual level.
//!
//! Each minute counts once, for any number of readings, so the 1 s readings of a busy time (task
//! 0558) move nothing. Each channel has its own usual level.
//!
//! Two questions, two answers. "Was the air full?" reads every reading: full air hides the router and
//! the line, whoever sends. "Was it full because of other senders?" (the cause, the note, the finding)
//! reads only the readings without our own load, on any Wi-Fi path of this host.

use super::accs::{IfAcc, RadioAcc, StallAcc};
use super::limits::{ANOMALY_BUCKET_S, tick_floor};
use super::stages::windows::{SIGNAL_WINDOW_S, Span, in_window};
use super::*;

pub(super) mod finding;
mod limits;
mod own_load;

use limits::*;

/// The channel around an outage in a busy time: its busy share then, and the usual one (%).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusyRaised {
    pub pct: f64,
    pub usual: f64,
}

/// One time in which the channel was much busier than usual.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BusyTime {
    /// Whole minutes: the start of the first one and the end of the last one.
    span: Span,
    freq_mhz: u32,
    /// The median of its minutes (%).
    pct: f64,
    usual: f64,
    /// Its readings without our own load.
    readings: Vec<(DateTime<Utc>, f64)>,
}

impl BusyTime {
    /// The median of its readings in `w` (%).
    fn pct_in(&self, w: Span) -> Option<f64> {
        median(in_window(&self.readings, w.0, w.1).iter().map(|(_, b)| *b))
    }
}

/// The busy times that hold `minute`, by index. Two can: they share the minute of a channel change.
/// `times` is in order, so this is a binary search.
fn holding(times: &[BusyTime], minute: i64) -> impl Iterator<Item = usize> + '_ {
    let first = times.partition_point(|t| minute_index(t.span.1) <= minute);
    (first..times.len()).take_while(move |i| minute_index(times[*i].span.0) <= minute)
}

/// What the busy rules keep of one Wi-Fi path besides the readings in [`RadioAcc::busy`].
#[derive(Default)]
pub(super) struct Channel {
    /// Time, frequency (MHz) and length (ms) of each reading of [`RadioAcc::busy`], in its order.
    on: Vec<(DateTime<Utc>, u32, u32)>,
    pub(super) own: own_load::OwnLoad,
    pub(super) ticks: finding::MinuteTicks,
    /// The busy times without our own load. Set by [`seal`], in order.
    times: Vec<BusyTime>,
    /// The busy times of all readings, also those with our own load. Set by [`seal`], in order.
    full: Vec<BusyTime>,
}

/// Takes one survey reading.
pub(super) fn record_load(a: &mut RadioAcc, ts: DateTime<Utc>, c: &ChannelLoad) {
    a.busy.push((ts, c.busy_pct));
    a.channel.on.push((ts, c.freq_mhz, u32::try_from(c.interval_ms).unwrap_or(u32::MAX)));
}

/// Sorts the readings of every path and finds its busy times.
pub(super) fn seal(ifs: &mut BTreeMap<String, IfAcc>) {
    let mut loud: Vec<i64> = ifs.values().flat_map(|a| a.radio.channel.own.loud()).collect();
    let mut own: Vec<i64> = ifs.values().flat_map(|a| a.radio.channel.own.unknown()).chain(loud.iter().copied()).collect();
    loud.sort_unstable();
    own.sort_unstable();
    for a in ifs.values_mut().map(|a| &mut a.radio) {
        // Two stable sorts by the same times: the lists stay in step.
        a.busy.sort_by_key(|(t, _)| *t);
        a.channel.on.sort_by_key(|(t, ..)| *t);
        let all = readings(&a.busy, &a.channel.on);
        let without =
            |held: &[i64]| -> Vec<BusyReading> { all.iter().filter(|r| !own_load::covers(held, r.ts, r.interval_ms)).copied().collect() };
        // A reading beside a load that nobody read is in the usual level: it can only raise it.
        let usual = usual_busy_levels(&without(&loud));
        a.channel.times = busy_times(&without(&own), &usual);
        a.channel.full = busy_times(&all, &usual);
    }
}

/// One survey reading of a Wi-Fi channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusyReading {
    pub ts: DateTime<Utc>,
    pub freq_mhz: u32,
    pub interval_ms: u32,
    pub pct: f64,
}

/// The usual busy share (%) of each channel (by its frequency in MHz): the one definition of "usual"
/// for a busy channel. Another part of the program calls this function and makes no second value.
///
/// It is the median over the minutes of the session on this channel, and each minute counts once with
/// the median of its readings, for any number of them. `readings` are all readings of one path in the
/// session (the kept data, not the last 24 h), in time order, without the ones in the time of our own
/// load. A channel with fewer than 30 such minutes has no usual level: it is absent, never 0.
/// A busy time that holds half of the minutes or more is itself the usual level.
#[must_use]
pub fn usual_busy_levels(readings: &[BusyReading]) -> BTreeMap<u32, f64> {
    let mut by_freq: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for m in minutes(readings) {
        by_freq.entry(m.freq_mhz).or_default().push(m.pct);
    }
    by_freq.into_iter().filter(|(_, v)| v.len() >= USUAL_MIN_MINUTES).filter_map(|(f, v)| Some((f, median(v)?))).collect()
}

/// The readings of one minute on one channel.
struct Minute {
    /// Minutes since the epoch.
    index: i64,
    freq_mhz: u32,
    /// The longest reading (ms).
    interval_ms: u32,
    readings: Vec<(DateTime<Utc>, f64)>,
    pct: f64,
}

/// The minutes of the sorted `readings`.
fn minutes(readings: &[BusyReading]) -> Vec<Minute> {
    let mut out: Vec<Minute> = Vec::new();
    for &BusyReading { ts, freq_mhz, interval_ms, pct } in readings {
        let index = minute_index(ts);
        match out.last_mut() {
            Some(m) if (m.index, m.freq_mhz) == (index, freq_mhz) => {
                m.readings.push((ts, pct));
                m.interval_ms = m.interval_ms.max(interval_ms);
            }
            _ => out.push(Minute { index, freq_mhz, interval_ms, readings: vec![(ts, pct)], pct }),
        }
    }
    for m in &mut out {
        m.pct = median(m.readings.iter().map(|(_, b)| *b)).unwrap_or(m.pct);
    }
    out
}

fn minute_index(ts: DateTime<Utc>) -> i64 {
    ts.timestamp().div_euclid(ANOMALY_BUCKET_S)
}

/// All readings of one path: the lists of [`RadioAcc::busy`] and [`Channel::on`] are in step.
fn readings(busy: &[(DateTime<Utc>, f64)], on: &[(DateTime<Utc>, u32, u32)]) -> Vec<BusyReading> {
    let one = |(&(ts, pct), &(_, freq_mhz, interval_ms))| BusyReading { ts, freq_mhz, interval_ms, pct };
    busy.iter().zip(on).map(one).collect()
}

/// The busy times in the readings of one path against its `usual` levels, in order.
fn busy_times(readings: &[BusyReading], usual: &BTreeMap<u32, f64>) -> Vec<BusyTime> {
    let minutes = minutes(readings);
    let start = |m: &Minute| usual.get(&m.freq_mhz).map(|u| (RAISED_RATIO * u).max(RAISED_FLOOR_PCT));
    let stays = |m: &Minute| usual.get(&m.freq_mhz).zip(start(m)).is_some_and(|(u, s)| m.pct >= u + STAY_PART * (s - u));
    let joined = |a: &Minute, b: &Minute| {
        let survey = HOLE_READINGS * i64::from(b.interval_ms) / (ANOMALY_BUCKET_S * 1000);
        a.freq_mhz == b.freq_mhz && b.index - a.index <= HOLE_MINUTES.max(survey) && stays(b)
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < minutes.len() {
        let starts = |m: &Minute| start(m).is_some_and(|s| m.pct >= s);
        if !starts(&minutes[i]) {
            i += 1;
            continue;
        }
        let len = 1 + minutes[i..].windows(2).take_while(|w| joined(&w[0], &w[1])).count();
        let run = &minutes[i..i + len];
        i += len;
        // The end is the last minute at the start limit: a slow way back is not "much busier".
        let last = run.iter().rposition(starts).unwrap_or(0);
        out.extend(usual.get(&run[0].freq_mhz).and_then(|u| busy_time(&run[..=last], *u)));
    }
    out
}

/// The busy time of the minutes `run`, when it is long enough.
fn busy_time(run: &[Minute], usual: f64) -> Option<BusyTime> {
    let (first, end) = (run.first()?.index, run.last()?.index + 1);
    if end - first < RAISED_MIN_MINUTES {
        return None;
    }
    let at = |minute: i64| DateTime::from_timestamp(minute * ANOMALY_BUCKET_S, 0);
    Some(BusyTime {
        span: (at(first)?, at(end)?),
        freq_mhz: run[0].freq_mhz,
        pct: median(run.iter().map(|m| m.pct))?,
        usual,
        readings: run.iter().flat_map(|m| m.readings.iter().copied()).collect(),
    })
}

impl RadioAcc {
    /// The time of `times` that holds at least [`OUTAGE_PART`] of the outage `start..end` with the
    /// window on each side. The window ends where the readings of the path begin and end.
    fn time_of<'a>(&self, times: &'a [BusyTime], start: DateTime<Utc>, end: DateTime<Utc>) -> Option<(&'a BusyTime, Span)> {
        let (first, last) = (self.busy.first()?.0, self.busy.last()?.0);
        let window = Duration::seconds(SIGNAL_WINDOW_S);
        let w = ((start - window).max(first.min(start)), (end + window).min(last.max(end)));
        let near = times[times.partition_point(|t| t.span.1 <= w.0)..].iter().take_while(|t| t.span.0 < w.1);
        let part = |t: &BusyTime| (t.span.1.min(w.1) - t.span.0.max(w.0)).as_seconds_f64() / (w.1 - w.0).as_seconds_f64();
        near.map(|t| (t, w)).find(|(t, _)| part(t) >= OUTAGE_PART)
    }

    /// The air was full around the outage `start..end`: the channel was much busier than usual, whoever
    /// sent, also this host. Without a reading near the outage (a slow survey) it has the share of the
    /// busy time.
    pub(super) fn air_full(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Option<BusyRaised> {
        let (time, w) = self.time_of(&self.channel.full, start, end)?;
        Some(BusyRaised { pct: time.pct_in(w).unwrap_or(time.pct), usual: time.usual })
    }

    /// The channel around the outage `start..end`, when it was much busier than usual because of
    /// other senders. `None` also when each reading near the outage was in the time of our own load, or
    /// of a load that nobody read.
    pub(super) fn busy_raised(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Option<BusyRaised> {
        let (time, w) = self.time_of(&self.channel.times, start, end)?;
        Some(BusyRaised { pct: time.pct_in(w)?, usual: time.usual })
    }

    /// The median busy share (%) around the outage, of all readings: the value of the fixed limit.
    pub(super) fn busy_around(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Option<f64> {
        let window = Duration::seconds(SIGNAL_WINDOW_S);
        median(in_window(&self.busy, start - window, end + window).iter().map(|(_, b)| *b))
    }

    /// The note `c_busy` of an outage (`ep`): the busy time that holds it, or a short peak in the
    /// context window `w` far above the session median `base`.
    pub(super) fn busy_note(&self, ep: Span, base: Option<f64>, w: Span) -> Option<Msg> {
        let note = |mx: String, base: String| crate::msg!("c_busy", "channel busy {mx}% (usual {base}%)", mx = mx, base = base);
        if let Some(r) = self.busy_raised(ep.0, ep.1) {
            return Some(note(shown_pct(r.pct), shown_pct(r.usual)));
        }
        let (mx, base) = (in_window(&self.busy, w.0, w.1).iter().map(|(_, b)| *b).reduce(f64::max)?, base?);
        (mx > (base + PEAK_JUMP_PCT).max(PEAK_MIN_PCT)).then(|| note(format!("{mx:.0}"), format!("{base:.0}")))
    }
}

/// The times of the stalls on an idle local link: the delay came from the air or from beyond it. Bytes
/// that were not read (`None`) do not show an idle link, so such a stall does not count.
fn idle_stalls(stall: &StallAcc, tick_s: f64) -> impl Iterator<Item = DateTime<Utc>> + '_ {
    let idle = move |bytes: u64| bytes as f64 / tick_floor(tick_s) < OWN_LOAD_BPS;
    stall.stall_events.iter().filter(move |(_, bytes)| bytes.is_some_and(idle)).map(|(t, _)| *t)
}

/// Stalls on an idle local link beside a reading at the fixed limit [`STALL_BUSY_PCT`]. The stalls of
/// a busy time are in its session finding.
pub(super) fn congestion_stalls(a: &IfAcc, tick_s: f64) -> u32 {
    let near = |t: DateTime<Utc>, b: DateTime<Utc>| (b - t).num_seconds().abs() <= STALL_WINDOW_S;
    let busy: Vec<DateTime<Utc>> = a.radio.busy.iter().filter(|(_, pct)| *pct >= STALL_BUSY_PCT).map(|(t, _)| *t).collect();
    idle_stalls(&a.stall, tick_s).filter(|t| busy.iter().any(|b| near(*t, *b))).count() as u32
}

/// A share (%) for a sentence: whole numbers from 10 on, below that one digit that says something, so
/// a usual level of 0.1 % is not "0".
pub(super) fn shown_pct(v: f64) -> String {
    let digits = if v >= 9.95 { 0 } else { usize::from(v < 0.095) + 1 };
    let s = format!("{v:.digits$}");
    let s = if digits > 0 { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "0" && v > 0.0 { "<0.01".into() } else { s.to_string() }
}

#[cfg(test)]
mod tests;
