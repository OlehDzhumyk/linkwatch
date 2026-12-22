//! The session finding of the busy times: when, how busy, and how much more the path failed then.

use super::super::accs::IfAcc;
use super::super::attribution::names_raised_channel;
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
}

/// What one part of the session had.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Counted {
    pub(super) ticks: u64,
    pub(super) bad: u64,
    /// Stalls on an idle local link.
    pub(super) stalls: u64,
}

impl Counted {
    fn add(&mut self, o: Self) {
        self.ticks += o.ticks;
        self.bad += o.bad;
        self.stalls += o.stalls;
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
    pub(super) during: Counted,
    pub(super) other: Counted,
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
    let (during, other) = counted(a, tick_s);
    let outages = named_outages(&a.radio, eps);
    let signals = weaker_signals(&a.radio);
    let mut out: Vec<HarmfulBusyTime> = (times.iter().zip(during).zip(outages).zip(signals))
        .filter(|(((_, during), outages), _)| does_harm(*outages, *during, other))
        .map(|(((t, during), _), signal)| HarmfulBusyTime {
            from: t.span.0,
            to: t.span.1,
            pct: t.pct,
            usual: t.usual,
            during,
            other,
            signal,
        })
        .collect();
    out.sort_by_key(|t| std::cmp::Reverse((t.during.bad, t.during.stalls)));
    out
}

/// What each busy time had, and what the other time had: each minute and each stall once in every busy
/// time that holds it, or once in the other time.
fn counted(a: &IfAcc, tick_s: f64) -> (Vec<Counted>, Counted) {
    let times = &a.radio.channel.times;
    let (mut during, mut other) = (vec![Counted::default(); times.len()], Counted::default());
    let mut add = |minute: i64, c: Counted| {
        let mut held = holding(times, minute).peekable();
        if held.peek().is_none() {
            other.add(c);
        }
        held.for_each(|i| during[i].add(c));
    };
    for m in &a.radio.channel.ticks.0 {
        add(m.minute, Counted { ticks: u64::from(m.ticks), bad: u64::from(m.bad), stalls: 0 });
    }
    idle_stalls(&a.stall, tick_s).for_each(|t| add(minute_index(t), Counted { stalls: 1, ..Default::default() }));
    (during, other)
}

/// The number of outages of each busy time that name the raised channel. An outage with another cause
/// (proven beyond the router, or a cable failed too) is no harm of the channel.
fn named_outages(a: &RadioAcc, eps: &[&Episode]) -> Vec<u32> {
    let times = &a.channel.times;
    let mut out = vec![0; times.len()];
    for e in eps.iter().filter(|e| names_raised_channel(&e.finding)) {
        if let Some((t, _)) = a.time_of(times, e.start, e.end) {
            out[times.partition_point(|o| o.span.0 < t.span.0)] += 1;
        }
    }
    out
}

/// The path failed (or answered very late) several times in the busy time, and clearly more often than
/// in the other time.
fn does_harm(outages: u32, during: Counted, other: Counted) -> bool {
    let more = |n: u64, o: u64| n > 0 && share(n, during.ticks) >= HARM_RATIO * share(o, other.ticks);
    (outages >= HARM_MIN_EVENTS && more(during.bad, other.bad))
        || (during.stalls >= u64::from(HARM_MIN_EVENTS) && more(during.stalls, other.stalls))
}

/// For each busy time: the median signal in it and in the time without a busy channel, both on its
/// channel, when it was at least [`SIGNAL_WEAKER_DB`] weaker.
fn weaker_signals(a: &RadioAcc) -> Vec<Option<(f64, f64)>> {
    let times = &a.channel.times;
    let on: BTreeMap<DateTime<Utc>, u32> = a.wifi_freqs.iter().copied().collect();
    let mut then: Vec<Vec<f64>> = vec![vec![]; times.len()];
    let mut calm: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for (at, dbm) in &a.signal {
        let (Some(freq), dbm) = (on.get(at), f64::from(*dbm)) else { continue };
        let mut held = holding(times, minute_index(*at)).peekable();
        if held.peek().is_none() {
            calm.entry(*freq).or_default().push(dbm);
        }
        held.filter(|i| times[*i].freq_mhz == *freq).for_each(|i| then[i].push(dbm));
    }
    let usual: BTreeMap<u32, f64> = calm.into_iter().filter_map(|(freq, v)| Some((freq, median(v)?))).collect();
    let weaker = |(t, then): (&BusyTime, Vec<f64>)| {
        let (then, usual) = (median(then)?, *usual.get(&t.freq_mhz)?);
        (then <= usual - SIGNAL_WEAKER_DB).then_some((then, usual))
    };
    times.iter().zip(then).map(weaker).collect()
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
