//! The session finding of the busy times: when, how busy, and how much more the path failed then.

use super::super::accs::IfAcc;
use super::super::attribution::NetworkCause;
use super::*;

/// The measured ticks and the bad ones of a path by minute, without the ticks of our own load and of a
/// late host.
#[derive(Default)]
pub(in crate::analyze) struct MinuteTicks(Vec<MinuteCount>);

#[derive(Clone, Copy)]
struct MinuteCount {
    minute: i64,
    ticks: u32,
    bad: u32,
}

impl MinuteTicks {
    pub(in crate::analyze) fn feed(&mut self, ts: DateTime<Utc>, bad: bool) {
        let minute = minute_index(ts);
        if self.0.last().is_none_or(|m| m.minute != minute) {
            self.0.push(MinuteCount { minute, ticks: 0, bad: 0 });
        }
        if let Some(m) = self.0.last_mut() {
            m.ticks += 1;
            m.bad += u32::from(bad);
        }
    }

    /// The ticks and the bad ticks of the minutes in `span`, or of all.
    fn count(&self, span: Option<Span>) -> Counted {
        let held = |m: &&MinuteCount| span.is_none_or(|s| (minute_index(s.0)..minute_index(s.1)).contains(&m.minute));
        self.0.iter().filter(held).fold(Counted::default(), |c, m| Counted {
            ticks: c.ticks + u64::from(m.ticks),
            bad: c.bad + u64::from(m.bad),
            stalls: c.stalls,
        })
    }
}

/// What one part of the session had.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Counted {
    ticks: u64,
    bad: u64,
    /// Stalls on an idle local link.
    stalls: u64,
}

impl Counted {
    fn minus(self, o: Self) -> Self {
        Self { ticks: self.ticks - o.ticks, bad: self.bad - o.bad, stalls: self.stalls - o.stalls }
    }

    /// The share (%) of the ticks that failed.
    fn bad_pct(self) -> f64 {
        share(self.bad, self.ticks)
    }
}

fn share(n: u64, of: u64) -> f64 {
    100.0 * n as f64 / of.max(1) as f64
}

/// One busy time in which the path failed more than in the other time.
#[derive(Debug, Clone, PartialEq)]
pub struct HarmfulBusyTime {
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    pct: f64,
    usual: f64,
    during: Counted,
    other: Counted,
    /// The median signal (dBm) then and in the other time on this channel, when it was weaker.
    signal: Option<(f64, f64)>,
}

/// The harmful busy times of one path, the one with the most bad ticks first. `eps` are its outages
/// that are not of the host.
pub(in crate::analyze) fn harmful(a: &IfAcc, eps: &[&Episode], tick_s: f64) -> Vec<HarmfulBusyTime> {
    let times = &a.radio.channel.times;
    if times.is_empty() {
        return vec![];
    }
    let stalls: Vec<DateTime<Utc>> = idle_stalls(&a.stall, tick_s).collect();
    let counted = |span: Option<Span>| Counted {
        stalls: stalls.iter().filter(|t| span.is_none_or(|s| (s.0..s.1).contains(t))).count() as u64,
        ..a.radio.channel.ticks.count(span)
    };
    let during: Vec<Counted> = times.iter().map(|t| counted(Some(t.span))).collect();
    let other = during.iter().fold(counted(None), |all, c| all.minus(*c));
    let mut out: Vec<HarmfulBusyTime> = times
        .iter()
        .zip(during)
        .filter(|(t, c)| {
            let held = |e: &Episode| a.radio.time_of(times, e.start, e.end).is_some_and(|(held, _)| held == *t);
            // An outage that is proven beyond the router has another cause: it is no harm of the channel.
            let named = |e: &Episode| e.finding.network_causes.contains(&NetworkCause::BusyChannel);
            does_harm(eps.iter().filter(|e| named(e) && held(e)).count() as u32, *c, other)
        })
        .map(|(t, during)| HarmfulBusyTime {
            from: t.span.0,
            to: t.span.1,
            pct: t.pct,
            usual: t.usual,
            during,
            other,
            signal: weaker_signal(&a.radio, t),
        })
        .collect();
    out.sort_by_key(|t| std::cmp::Reverse((t.during.bad, t.during.stalls)));
    out
}

/// The path failed (or answered very late) several times in the busy time, and clearly more often than
/// in the other time.
fn does_harm(outages: u32, during: Counted, other: Counted) -> bool {
    let more = |n: u64, o: u64| n > 0 && share(n, during.ticks) >= HARM_RATIO * share(o, other.ticks);
    (outages >= HARM_MIN_EVENTS && more(during.bad, other.bad))
        || (during.stalls >= u64::from(HARM_MIN_EVENTS) && more(during.stalls, other.stalls))
}

/// The median signal in the busy time and in the other time, both on the channel of the busy time,
/// when it was at least [`SIGNAL_WEAKER_DB`] weaker.
fn weaker_signal(a: &RadioAcc, t: &BusyTime) -> Option<(f64, f64)> {
    let on: BTreeMap<DateTime<Utc>, u32> = a.wifi_freqs.iter().copied().collect();
    let in_a_busy_time = |at: DateTime<Utc>| a.channel.times.iter().any(|t| (t.span.0..t.span.1).contains(&at));
    let here = || a.signal.iter().filter(|(at, _)| on.get(at) == Some(&t.freq_mhz));
    let then = median(here().filter(|(at, _)| (t.span.0..t.span.1).contains(at)).map(|(_, s)| f64::from(*s)))?;
    let usual = median(here().filter(|(at, _)| !in_a_busy_time(*at)).map(|(_, s)| f64::from(*s)))?;
    (then <= usual - SIGNAL_WEAKER_DB).then_some((then, usual))
}

/// The lines of the report about the harmful busy times of `iface`, with times in `tz`.
pub(in crate::analyze) fn messages(iface: &str, times: &[HarmfulBusyTime], tz: FixedOffset) -> Vec<Msg> {
    let mut out = Vec::new();
    for t in times.iter().take(TIMES_SHOWN) {
        let day = |t: DateTime<Utc>| t.with_timezone(&tz).format("%m-%d %H:%M").to_string();
        out.push(crate::msg!(
            "f_busy_raised",
            "{iface}: the Wi-Fi channel was much busier than usual from {from} to {to}: {busy}% of the time, {usual}% is usual, with little traffic of this computer. In this time {fail}% of the measurements failed, in the other time {fail_other}%; very late answers on an idle link: {stalls}. The busy channel is a likely reason, not a proven one.",
            iface = iface,
            from = day(t.from),
            to = day(t.to),
            busy = shown_pct(t.pct),
            usual = shown_pct(t.usual),
            fail = shown_pct(t.during.bad_pct()),
            fail_other = shown_pct(t.other.bad_pct()),
            stalls = t.during.stalls
        ));
        if let Some((then, usual)) = t.signal {
            out.push(crate::msg!(
                "f_busy_raised_signal",
                "{iface}: from {from} to {to} the Wi-Fi signal was weaker too: {dbm} dBm, {usual} dBm is usual. The report cannot say which of the two was the reason.",
                iface = iface,
                from = day(t.from),
                to = day(t.to),
                dbm = crate::verdict::printed_dbm(then),
                usual = crate::verdict::printed_dbm(usual)
            ));
        }
    }
    if times.len() > TIMES_SHOWN {
        out.push(crate::msg!(
            "f_busy_raised_more",
            "{iface}: {n} more time(s) with a much busier Wi-Fi channel and more failures than usual.",
            iface = iface,
            n = times.len() - TIMES_SHOWN
        ));
    }
    out
}
