//! The `check` line of retention (task 0326, ADR 0013 D1 rule 3 and D3 guard 5): the config
//! limits, the clock state of age deletion and the bytes over the budget.

use super::{Item, Level, item};
use lw_config::Config;
use lw_model::{Retention, RetentionClock, RetentionEvent};

const NAME: &str = "retention";

/// The retention item of `cfg`: reads the state file of the last pass in the data dir.
pub(crate) fn item_of(cfg: &Config) -> Item {
    let r = &cfg.storage.retention;
    line(r, r.is_on().then(|| lw_store::retention::status(&cfg.data_dir)).flatten())
}

/// The item from the config and the last pass (`None`: no pass yet).
fn line(r: &Retention, last: Option<RetentionEvent>) -> Item {
    if !r.is_on() {
        return item(Level::Info, NAME, "off: no data is deleted by age or size", None);
    }
    if let Some((what, fix)) = r.problem() {
        return item(Level::Fail, NAME, what, Some(&fix));
    }
    let limits = format!("max_age_days {}, max_bytes {}", r.max_age_days, r.max_bytes);
    let Some(ev) = last else {
        return item(Level::Ok, NAME, format!("{limits}; no pass yet"), None);
    };
    if let Some(over) = ev.over_budget_bytes {
        let detail = format!("{limits}; {over} bytes over max_bytes: only data that is never deleted is left");
        return item(Level::Warn, NAME, detail, Some("raise storage.retention.max_bytes or free the disk"));
    }
    let (level, state) = clock_text(r, &ev);
    // Only `unsynced` warns; a hold or a new clock waits by design and has nothing to repair.
    let fix = (level == Level::Warn)
        .then_some("enable systemd-timesyncd, or chrony with its command port on (age deletion needs a proof of sync)");
    item(level, NAME, format!("{limits}; {state}"), fix)
}

/// The level and the text of the clock state of age deletion (ADR 0013 D3 guard 5).
fn clock_text(r: &Retention, ev: &RetentionEvent) -> (Level, String) {
    let n = ev.age_backlog_days;
    let at = |t: Option<chrono::DateTime<chrono::Utc>>| t.map_or_else(|| "?".to_string(), |t| t.format("%Y-%m-%d %H:%M UTC").to_string());
    if r.max_age_days == 0 {
        return (Level::Ok, "no age limit".into());
    }
    match ev.clock {
        RetentionClock::Unsynced => {
            (Level::Warn, format!("age deletion waits: clock not in sync since {} ({n} old days kept)", at(ev.since)))
        }
        RetentionClock::Hold => (Level::Info, format!("age deletion waits after a clock step until {} ({n} old days kept)", at(ev.until))),
        _ if ev.ahead_days.is_some() => (
            Level::Info,
            format!(
                "clock moved {} days ahead of the newest data at {} (age deletion runs slowly)",
                ev.ahead_days.unwrap_or(0),
                at(ev.ahead_at)
            ),
        ),
        RetentionClock::Suspect => (Level::Info, format!("age deletion runs slowly while the clock is new ({n} old days left)")),
        RetentionClock::Stable | RetentionClock::Other => (Level::Ok, format!("age deletion runs ({n} old days left)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn on() -> Retention {
        Retention { max_age_days: 30, max_bytes: 1 << 30, ..Retention::default() }
    }

    fn ev(clock: RetentionClock) -> RetentionEvent {
        RetentionEvent {
            clock,
            since: Some(chrono::Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap()),
            until: Some(chrono::Utc.with_ymd_and_hms(2026, 3, 2, 10, 0, 0).unwrap()),
            ahead_days: None,
            age_backlog_days: 4,
            deleted: vec![],
            over_budget_bytes: None,
            ahead_at: None,
        }
    }

    #[test]
    fn the_retention_line_names_the_state_and_its_fix() {
        let rows: Vec<(&str, Retention, Option<RetentionEvent>, Level, &str)> = vec![
            ("off", Retention::default(), Some(ev(RetentionClock::Unsynced)), Level::Info, "off: no data is deleted"),
            ("budget too small", Retention { max_bytes: 1 << 20, ..on() }, None, Level::Fail, "is below"),
            ("no pass yet", on(), None, Level::Ok, "no pass yet"),
            (
                "unsynced",
                on(),
                Some(ev(RetentionClock::Unsynced)),
                Level::Warn,
                "clock not in sync since 2026-03-01 10:00 UTC (4 old days kept)",
            ),
            (
                "hold: in sync, it waits; no fix",
                on(),
                Some(ev(RetentionClock::Hold)),
                Level::Info,
                "after a clock step until 2026-03-02 10:00 UTC (4 old days kept)",
            ),
            ("suspect", on(), Some(ev(RetentionClock::Suspect)), Level::Info, "runs slowly while the clock is new (4 old days left)"),
            (
                "ahead",
                on(),
                Some(RetentionEvent {
                    ahead_days: Some(40),
                    ahead_at: Some(chrono::Utc.with_ymd_and_hms(2026, 2, 20, 8, 0, 0).unwrap()),
                    ..ev(RetentionClock::Stable)
                }),
                Level::Info,
                "clock moved 40 days ahead of the newest data at 2026-02-20 08:00 UTC",
            ),
            ("stable", on(), Some(ev(RetentionClock::Stable)), Level::Ok, "age deletion runs (4 old days left)"),
            (
                "over budget",
                on(),
                Some(RetentionEvent { over_budget_bytes: Some(7), ..ev(RetentionClock::Stable) }),
                Level::Warn,
                "7 bytes over max_bytes",
            ),
        ];
        for (name, r, last, level, text) in rows {
            let i = line(&r, last);
            assert_eq!(i.level, level, "{name}");
            assert!(i.detail.contains(text), "{name}: {}", i.detail);
            assert_eq!(i.fix.is_some(), matches!(level, Level::Warn | Level::Fail), "{name}: a fix with each problem");
        }
    }
}
