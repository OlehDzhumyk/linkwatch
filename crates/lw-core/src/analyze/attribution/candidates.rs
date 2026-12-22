//! Host effects that apply to one incident, with what each can explain (section 4 of the design).

use super::{DriverReset, Evidence, IncidentFacts, Strength, Suspect, limits};
use crate::analyze::limits::tick_floor;
use crate::analyze::stages::windows::HOST_NEAR_BEFORE_S;
use crate::model::{EventKind, HostAlertCause, HostAlertKind, IfaceRole, Msg, host_alert_iface};
use chrono::{DateTime, Duration, Utc};

pub(super) struct Candidate {
    pub suspect: Suspect,
    pub explains_s: f64,
    pub strength: Strength,
    /// Breaks only this interface (other paths failing then contradicts it).
    pub iface_only: bool,
}

pub(super) fn secs(v: f64) -> String {
    format!("{v:.0}")
}

/// Host effects that apply to this incident, with what they can explain.
pub(super) fn candidates(f: &IncidentFacts) -> (Vec<Candidate>, Vec<Evidence>) {
    let t = tick_floor(f.tick_s);
    let d = f.duration_s.max(t);
    let mut c = Vec::new();
    let mut notes = Vec::new();
    own_load(f, t, &mut c);
    host_faults(f, t, d, &mut c, &mut notes);
    for x in &mut c {
        x.explains_s = x.explains_s.clamp(0.0, d);
    }
    (c, notes)
}

/// Effects of the monitor's own work and load: scan, speed test, heavy traffic, late ticks.
fn own_load(f: &IncidentFacts, t: f64, c: &mut Vec<Candidate>) {
    if f.own.scan + f.own.scan_tail > 0 && f.role == IfaceRole::Wifi {
        // The base and the tail both stand for the time after the last scan tick: the larger
        // counts, never both (task 0204). A tail without scan ticks gets no base.
        let tail_s = f.own.scan_tail as f64 * t;
        let after_s = if f.own.scan > 0 { tail_s.max(limits::SCAN_BASE_S) } else { tail_s };
        c.push(Candidate {
            suspect: Suspect::Scan,
            explains_s: (f.own.scan as f64 * t + after_s).min(limits::SCAN_MAX_S),
            strength: Strength::Strong,
            iface_only: true,
        });
    }
    if f.own.speedtest > 0 {
        c.push(Candidate {
            suspect: Suspect::SpeedTest,
            explains_s: (f.own.speedtest as f64 * t + limits::SPEEDTEST_BASE_S).min(limits::SPEEDTEST_MAX_S),
            strength: Strength::Strong,
            iface_only: false,
        });
    }
    if f.own.self_traffic > 0 {
        c.push(Candidate {
            suspect: Suspect::SelfTraffic,
            explains_s: (f.own.self_traffic as f64 * t + limits::SELF_TRAFFIC_BASE_S).min(limits::SELF_TRAFFIC_MAX_S),
            strength: Strength::Strong,
            iface_only: true,
        });
    }
    if f.own.overrun > 0 {
        let strong = f.ticks > 0 && f64::from(f.own.overrun) >= limits::OVERRUN_STRONG_SHARE * f64::from(f.ticks);
        c.push(Candidate {
            suspect: Suspect::Overrun,
            // The wall time of the late ticks, not one tick each: a 2.8 s freeze blinds about
            // three ticks (task 0350). Each tick is capped in `OwnTicks::late_tick_s`.
            explains_s: f.own.overrun_ms as f64 / 1000.0,
            strength: if strong { Strength::Strong } else { Strength::Weak },
            iface_only: false,
        });
    }
}

/// Faults of the host itself: suspend, driver reset, throttling, low memory, clock step, power save.
fn host_faults(f: &IncidentFacts, t: f64, d: f64, c: &mut Vec<Candidate>, notes: &mut Vec<Evidence>) {
    if f.suspend_near {
        // The bound of the dose: after resume the host needs only the recovery (task 0496).
        let explains_s = d.min(limits::SUSPEND_RECOVER_MAX_S);
        c.push(Candidate { suspect: Suspect::Suspend, explains_s, strength: Strength::Confirmed, iface_only: false });
    }
    match f.driver_reset.map(|r| (r.offset_s, r.is_near_start(t))) {
        // The bound of the dose: after the reset the adapter needs only its recovery (task 0502).
        Some((_, true)) => c.push(Candidate {
            suspect: Suspect::DriverReset,
            explains_s: d.min(limits::DRIVER_RESET_RECOVER_MAX_S),
            strength: Strength::Strong,
            iface_only: true,
        }),
        // The facts hold no reset from before the window, so this one came after the start.
        Some((off, false)) => notes.push(Evidence {
            suspect: Some(Suspect::DriverReset),
            explains_s: 0.0,
            host: false,
            msg: crate::msg!(
                "a_driver_reset_after",
                "The driver reset came {s} s after the outage began: a consequence, not the cause.",
                s = secs(off)
            ),
        }),
        None => {}
    }
    if f.throttled_near {
        c.push(Candidate { suspect: Suspect::Throttling, explains_s: limits::THROTTLE_MAX_S, strength: Strength::Weak, iface_only: false });
    }
    if f.low_memory_near {
        c.push(Candidate {
            suspect: Suspect::LowMemory,
            explains_s: limits::LOW_MEMORY_MAX_S,
            strength: Strength::Weak,
            iface_only: false,
        });
    }
    if f.clock_jump_near {
        c.push(Candidate {
            suspect: Suspect::ClockJump,
            explains_s: limits::CLOCK_JUMP_MAX_S,
            strength: Strength::Strong,
            iface_only: false,
        });
    }
    if f.power_save_on && f.role == IfaceRole::Wifi {
        c.push(Candidate {
            suspect: Suspect::PowerSave,
            explains_s: if f.ticks <= limits::POWER_SAVE_MAX_TICKS { d } else { 0.0 },
            strength: Strength::Weak,
            iface_only: true,
        });
    }
}

impl DriverReset {
    /// A reset at `at` as seen by a run of bad ticks from `start`.
    pub fn seen_at(at: DateTime<Utc>, cause: Option<HostAlertCause>, start: DateTime<Utc>) -> Self {
        DriverReset { offset_s: (at - start).num_milliseconds() as f64 / 1000.0, cause }
    }

    /// The reset that counts for a run of bad ticks of `iface` from `start`, with its time: the
    /// earliest one in `events` from [`HOST_NEAR_BEFORE_S`] before the start. It counts also when
    /// it came too late to be the cause ([`Self::is_near_start`]), and a later one never replaces
    /// it. The one pick for the report and the live open run; the caller limits the late end.
    pub fn first_for_run<'a>(
        events: impl IntoIterator<Item = (DateTime<Utc>, &'a EventKind)>,
        iface: &str,
        start: DateTime<Utc>,
    ) -> Option<(DateTime<Utc>, Self)> {
        let from = start - Duration::seconds(HOST_NEAR_BEFORE_S);
        events
            .into_iter()
            .filter_map(|(at, ev)| match ev {
                EventKind::HostAlert { alert: HostAlertKind::DriverReset, detail, iface: i, cause }
                    if at >= from && host_alert_iface(i.as_deref(), detail) == Some(iface) =>
                {
                    Some((at, Self::seen_at(at, *cause, start)))
                }
                _ => None,
            })
            .min_by_key(|(at, _)| *at)
    }

    /// Whether this reset is near enough to the start of its run of bad ticks to be its cause, at
    /// a tick of `tick_s` seconds: from [`HOST_NEAR_BEFORE_S`] before the start to
    /// [`driver_reset_max_offset_s`] after it. The one rule for the attribution of the report and
    /// the origin of the live open run.
    pub fn is_near_start(self, tick_s: f64) -> bool {
        self.offset_s >= -(HOST_NEAR_BEFORE_S as f64) && self.offset_s <= driver_reset_max_offset_s(self.cause, tick_floor(tick_s))
    }

    /// Whether this reset explains a whole run of bad ticks of `run_s` seconds: it is near the
    /// start ([`Self::is_near_start`]) and the run is not longer than the recovery after a reset
    /// ([`limits::DRIVER_RESET_RECOVER_MAX_S`]). The live open run uses it; the report applies the
    /// same bound in its grade.
    pub fn explains_run(self, tick_s: f64, run_s: f64) -> bool {
        self.is_near_start(tick_s) && run_s <= limits::DRIVER_RESET_RECOVER_MAX_S + 1e-9
    }
}

/// How late after the start a driver reset is still the cause. An "interface gone" alert has the
/// exact time; an index change (or an unknown or missing cause) only bounds it. Both are stamped
/// by a tick, so the fixed window never ends before the tick-scaled one (task 0335).
fn driver_reset_max_offset_s(cause: Option<HostAlertCause>, t: f64) -> f64 {
    let ticks_s = limits::DRIVER_GONE_MAX_OFFSET_TICKS * t;
    match cause {
        Some(HostAlertCause::Gone) => ticks_s,
        Some(HostAlertCause::IndexChange | HostAlertCause::Other) | None => limits::DRIVER_RESET_MAX_OFFSET_S.max(ticks_s),
    }
}

/// The evidence line of one host suspect.
pub(super) fn suspect_msg(s: Suspect, explains_s: f64) -> Msg {
    let s_ = secs(explains_s);
    match s {
        Suspect::Scan => crate::msg!("a_scan", "Own Wi-Fi scan during the outage: explains up to {s} s.", s = s_),
        Suspect::SpeedTest => crate::msg!("a_speed_test", "Own speed test during the outage: explains up to {s} s.", s = s_),
        Suspect::SelfTraffic => crate::msg!("a_self_traffic", "The host's own heavy traffic on this path: explains up to {s} s.", s = s_),
        Suspect::Overrun => crate::msg!("a_overrun", "Late probe ticks (host CPU or disk stalls): explain {s} s.", s = s_),
        Suspect::Suspend => crate::msg!(
            "a_suspend",
            "The host was suspended and measured nothing while asleep. This explains only the reconnect after resume, not a longer outage."
        ),
        Suspect::DriverReset => {
            crate::msg!("a_driver_reset", "The network adapter of this path reset or went away at the start of the outage.")
        }
        Suspect::Throttling => {
            crate::msg!("a_throttling", "Undervoltage or thermal throttling near the outage: explains up to {s} s.", s = s_)
        }
        Suspect::LowMemory => crate::msg!("a_low_memory", "The host was low on memory near the outage: explains up to {s} s.", s = s_),
        Suspect::PowerSave => {
            if explains_s > 0.0 {
                crate::msg!("a_power_save", "Wi-Fi power-save was on: explains a {s} s drop (missed beacons).", s = s_)
            } else {
                crate::msg!("a_power_save_too_long", "Wi-Fi power-save was on, but it cannot cause a full outage this long.")
            }
        }
        Suspect::ClockJump => crate::msg!("a_clock_jump", "The host clock was stepped: explains up to {s} s of tick timing.", s = s_),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web UI shows the text of the code, the Markdown the text of the message: one text.
    #[test]
    fn the_suspend_text_is_the_text_of_the_web_ui() {
        let line = format!("\"m.a_suspend\": \"{}\",", suspect_msg(Suspect::Suspend, 30.0).text);
        assert!(include_str!("../../../../../src/web/ui/src/locale_en.ts").contains(&line), "{line}");
    }

    /// A reset as `(milliseconds from the run start, interface, cause)`.
    type Reset = (i64, &'static str, HostAlertCause);

    #[test]
    fn the_reset_of_a_run_is_the_earliest_one_of_its_interface_from_the_window_start() {
        use HostAlertCause::{Gone, IndexChange};
        const W: &str = "wlo1";
        let start = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let s = |sec: i64| sec * 1000;
        let edge = s(-HOST_NEAR_BEFORE_S);
        // (case, resets in any order, the offset in ms and cause that count)
        type Row = (&'static str, Vec<Reset>, Option<(i64, HostAlertCause)>);
        let rows: [Row; 6] = [
            ("one before the window, one in it", vec![(edge - s(1), W, Gone), (s(-2), W, IndexChange)], Some((s(-2), IndexChange))),
            ("1 ms before the window start", vec![(edge - 1, W, Gone), (s(-2), W, IndexChange)], Some((s(-2), IndexChange))),
            ("exactly at the window start", vec![(edge, W, Gone), (s(-2), W, IndexChange)], Some((edge, Gone))),
            ("another interface", vec![(s(-5), "eth0", Gone)], None),
            ("the earliest, not the first in the list", vec![(s(40), W, Gone), (s(3), W, IndexChange)], Some((s(3), IndexChange))),
            ("too late to be the cause, still the one", vec![(s(500), W, Gone)], Some((s(500), Gone))),
        ];
        for (case, resets, want) in rows {
            let events: Vec<_> = resets
                .iter()
                .map(|&(ms, iface, cause)| {
                    let alert = HostAlertKind::DriverReset;
                    let ev = EventKind::HostAlert { alert, detail: "d".into(), iface: Some(iface.into()), cause: Some(cause) };
                    (start + Duration::milliseconds(ms), ev)
                })
                .collect();
            let got = DriverReset::first_for_run(events.iter().map(|(t, ev)| (*t, ev)), W, start);
            let want = want
                .map(|(ms, cause)| (start + Duration::milliseconds(ms), DriverReset { offset_s: ms as f64 / 1000.0, cause: Some(cause) }));
            assert_eq!(got, want, "{case}");
        }
    }
}
