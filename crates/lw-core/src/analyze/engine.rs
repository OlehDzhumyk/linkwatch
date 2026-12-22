//! The analyzer: it feeds envelopes to stage `ingest` and then runs the other stages in order
//! (docs/ARCHITECTURE.md §3.1, `stages/`). It holds no rule of its own.

use super::accs::parts;
use super::ingest::Ingested;
use super::stages::*;
use super::*;
use windows::EVENING_HOURS;

pub(super) use super::accs::{HostAcc, IfAcc};

pub struct Analyzer {
    opts: Opts,
    /// Everything stage `ingest` keeps from the envelopes pushed so far.
    data: Ingested,
}

/// The exact percentile of a whole list: the tests compare the counts per value with it.
#[cfg(test)]
pub(super) fn pct(v: &mut [f32], p: f64) -> Option<f64> {
    v.sort_by(|a, b| a.total_cmp(b));
    rank(v.len(), p).map(|i| f64::from(v[i]))
}

/// The index of the part `p` (0 to 1) in a sorted list of `n` values: the nearest one, the upper of
/// two. The one rule for `pct` (tests) and [`super::rtt_counts::quantile`]. `None` for an empty list.
pub(super) fn rank(n: usize, p: f64) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(((last as f64 * p).round() as usize).min(last))
}

pub(super) fn minute(t: DateTime<Utc>) -> DateTime<Utc> {
    t.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(t)
}

/// The hour of `t` in the session's time zone `tz` ([`Opts::tz`]).
pub(super) fn local_hour(t: DateTime<Utc>, tz: FixedOffset) -> u32 {
    t.with_timezone(&tz).hour()
}

/// `t` falls in the local evening hours ([`EVENING_HOURS`]) of the session's time zone.
pub(super) fn is_evening(t: DateTime<Utc>, tz: FixedOffset) -> bool {
    EVENING_HOURS.contains(&(local_hour(t, tz) as usize))
}

impl Analyzer {
    pub fn new(opts: Opts) -> Self {
        Self { opts, data: Ingested::default() }
    }

    /// Takes one envelope that the reader left out at the line cap, for the ISP hop rule only
    /// (`hop::HopKnown::seed`). A line left out can be a sample or an ISP hop note. A note
    /// counts for the samples after it. So the caller can call this between two calls of
    /// [`Analyzer::push`]: before the first sample that follows the note (`hop::event_first`).
    pub fn seed_hop(&mut self, e: &Envelope) {
        self.data.hop.seed(e);
    }

    /// Stage `ingest`: takes one envelope.
    pub fn push(&mut self, e: &Envelope) {
        self.data.push(&self.opts, e);
    }

    /// Run the stages in order and build the report. Consumes the analyzer. The loaders use
    /// [`Analyzer::report`], which keeps the analyzer; this form is for tests.
    #[cfg(any(test, feature = "test-util"))]
    pub fn finish(mut self, router: &[RouterLine]) -> Report {
        self.report(router)
    }

    /// Build the report of everything pushed so far. The analyzer stays usable: push more and
    /// call again. The result is the same as [`Analyzer::finish`] on an analyzer that was fed
    /// the same envelopes in one go.
    ///
    /// Takes `&mut self` only to sort lists in place (time order) and to settle the RTT counts,
    /// which adds no copy of the large lists. Sorting does not change any result, and a list that
    /// is already sorted stays sorted. The open episode of each interface is closed on a copy.
    pub fn report(&mut self, router: &[RouterLine]) -> Report {
        let d = &mut self.data;
        d.seal();
        let (tick_s, micro_max_s) = (self.opts.tick_s, self.opts.micro_max_s);
        let tick = Duration::milliseconds((tick_s * 1000.0) as i64);
        let overrun_pct = observer::overrun_pct(&parts(&d.ifs, |a| &a.link), &parts(&d.ifs, |a| &a.own));

        // 1. episodes
        let mut closed = episodes::finalize(d.closed.clone(), &d.ifs, tick, tick_s);
        // 1b. our speed test on a path behind the same gateway is own load (rule A15)
        shared_wan::add_shared_load(&mut closed, &d.speed_load, &d.wan_keys, tick_s);

        // 2. cross_path: the layer verdict of each episode
        let paths = cross_path::analyze(&closed, &parts(&d.ifs, |a| &a.link), tick_s);

        // 3. attribute: cause, finding and origin; the public episodes
        let router_events = telemetry::router_events(&d.router);
        let mut episodes = facts::attribute(
            closed,
            paths,
            &facts::FactsInput {
                events: &d.events,
                host: &d.host,
                router_events: &router_events,
                router_log: router,
                radios: &parts(&d.ifs, |a| &a.radio),
                tick_s,
            },
        );

        // 4. context: notes, router log matches, monitor gaps, security events
        context::annotate(&mut episodes, &context_input(d, &self.opts, router));
        let notices = context::notices(&episodes, &d.events, router, self.opts.tz);

        // 5. per-interface totals (observer incidents excluded) and coverage
        let params = iface_params(d, &self.opts, tick);
        let ifaces = iface_report::build(&mut d.ifs, &episodes, &params);
        // The M16 count of step 9 reads the hop flags, which end here.
        let beyond_hop_unknown = masking::beyond_router_hop_unknown(&episodes);
        let mut episodes: Vec<Episode> = episodes.into_iter().map(|(e, _)| e).collect();

        // 6. incidents: merge, observer/load split
        let counts = incidents::merge(&episodes);

        // 7. telemetry reports, 8. observer trust
        let router_report = telemetry::router_report(&mut d.router);
        let lan_report = telemetry::lan_report(&d.lan_samples, self.opts.tz);
        let observer = observer::assess(&observer::ObserverInput {
            host: &d.host,
            ifaces: &ifaces.ifaces,
            observer_incidents: counts.observer,
            overrun_pct,
            self_traffic_bps: self.opts.self_traffic_bps,
            self_traffic_pps: self.opts.self_traffic_pps,
        });

        // 9. masking: session blinds and the confidence cap
        let blinds = masking::session_blinds(&masking::BlindInput {
            host: &d.host,
            ifaces: &ifaces.ifaces,
            events: &d.events,
            rtts: parts(&d.ifs, |a| &a.rtt),
            owns: parts(&d.ifs, |a| &a.own),
            speedtests: &d.speedtests,
            tick_s,
            session_hours: summary::session_hours(d.from, d.to),
            trust: observer.trust.level,
            tz: self.opts.tz,
            beyond_hop_unknown,
        });
        masking::cap_polluted(&mut episodes, observer.trust.level);

        // 10. summary
        summary::assemble(summary::Parts {
            outage_start: episodes::open_outage_start(&d.ifs, d.to, self.opts.merge_gap_s),
            from: d.from,
            to: d.to,
            tick_s,
            micro_max_s,
            tz: self.opts.tz,
            episodes,
            ifaces,
            counts,
            notices,
            observer,
            blinds,
            router: router_report,
            lan: lan_report,
            dns_servers: d.dns_servers.clone(),
        })
    }
}

/// The options and the session times of the stage `iface_report`.
fn iface_params(d: &Ingested, opts: &Opts, tick: Duration) -> iface_report::IfaceParams {
    iface_report::IfaceParams {
        tick_s: opts.tick_s,
        tick,
        micro_max_s: opts.micro_max_s,
        z: opts.z,
        tz: opts.tz,
        span_s: super::coverage::span_s(d.from, d.to, opts.tick_s),
        session: d.from.zip(d.to),
        power_save_read: d.host.power_save_read(),
    }
}

/// What the stage `context` reads of the ingested data.
fn context_input<'a>(d: &'a Ingested, opts: &Opts, router: &'a [RouterLine]) -> context::ContextInput<'a> {
    context::ContextInput {
        events: &d.events,
        links: parts(&d.ifs, |a| &a.link),
        radios: parts(&d.ifs, |a| &a.radio),
        speedtests: &d.speedtests,
        router_log: router,
        lan_samples: &d.lan_samples,
        context_s: opts.context_s,
        tz: opts.tz,
    }
}
