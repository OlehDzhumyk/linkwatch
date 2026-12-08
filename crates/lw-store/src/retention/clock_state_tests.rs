//! The rows of the clock state table (module doc of `clock_state`), one test each.

use super::*;
use chrono::TimeZone;

const H: u64 = 3600;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap()
}

/// A reading `wall_s` after `t0` on the wall clock and `boot_s` on CLOCK_BOOTTIME of `boot`.
fn rd(synced: bool, wall_s: i64, boot_s: u64, boot: &str) -> Reading {
    Reading { synced, wall: t0() + chrono::Duration::seconds(wall_s), boot_s, boot_id: boot.into() }
}

/// Passes once per hour from `from` (boot clock and wall clock move together) for `hours`.
fn run(mut s: Saved, synced: bool, from: u64, hours: u64, boot: &str) -> Saved {
    for k in 1..=hours {
        let b = from + k * H;
        s = advance(Some(&s), &rd(synced, b as i64, b, boot), None);
    }
    s
}

fn stable() -> Saved {
    let s = advance(None, &rd(true, 0, 0, "a"), None);
    let s = run(s, true, 0, 25, "a");
    assert_eq!(s.clock, RetentionClock::Stable);
    s
}

#[test]
fn not_synced_deletes_nothing_by_age() {
    let s = advance(None, &rd(false, 0, 100, "a"), None);
    assert_eq!((s.clock, allowance(&s).days), (RetentionClock::Unsynced, 0));
    let s = run(s, false, 100, 48, "a");
    assert_eq!((s.clock, allowance(&s).days), (RetentionClock::Unsynced, 0), "never stable without sync");
}

#[test]
fn a_new_boot_or_a_missing_file_is_suspect_after_sync_then_stable_after_24_h() {
    let s = advance(None, &rd(true, 0, 0, "a"), None);
    assert_eq!(s.clock, RetentionClock::Suspect, "a new boot is never stable at once");
    assert_eq!(allowance(&s), Allowance { days: AGE_DAYS_PER_DAY, capped: true });
    let s = run(s, true, 0, 23, "a");
    assert_eq!(s.clock, RetentionClock::Suspect);
    let s = run(s, true, 23 * H, 1, "a");
    assert_eq!(s.clock, RetentionClock::Stable);
    assert_eq!(allowance(&s), Allowance { days: AGE_BATCH_DAYS, capped: false });
}

#[test]
fn a_forward_step_while_synced_holds_24_h_then_suspect_then_stable() {
    let s = stable();
    let boot = 25 * H;
    // One hour of boot time, three hours of wall time: a step of 2 h.
    let s = advance(Some(&s), &rd(true, (boot + 3 * H) as i64, boot + H, "a"), None);
    assert_eq!((s.clock, allowance(&s).days), (RetentionClock::Hold, 0));
    assert_eq!(hold_until(&s), Some(t0() + chrono::Duration::seconds((boot + 3 * H + 24 * H) as i64)), "the event says until T");
    let mut s = s;
    for k in 1..=24 {
        let b = boot + H + k * H;
        s = advance(Some(&s), &rd(true, (b + 2 * H) as i64, b, "a"), None);
        let want = if k < 24 { RetentionClock::Hold } else { RetentionClock::Suspect };
        assert_eq!(s.clock, want, "hour {k}");
    }
    let s = run_offset(s, boot + 25 * H, 24, 2 * H);
    assert_eq!(s.clock, RetentionClock::Stable);
}

/// As `run`, with the wall clock `offset` seconds ahead of the boot clock.
fn run_offset(mut s: Saved, from: u64, hours: u64, offset: u64) -> Saved {
    for k in 1..=hours {
        let b = from + k * H;
        s = advance(Some(&s), &rd(true, (b + offset) as i64, b, "a"), None);
    }
    s
}

#[test]
fn a_step_at_the_first_sync_is_a_correction_not_a_hold() {
    let s = advance(None, &rd(false, -400 * 86_400, 10, "a"), None); // a Pi without RTC starts in the past
    let s = advance(Some(&s), &rd(true, 0, 70, "a"), None);
    assert_eq!(s.clock, RetentionClock::Suspect);
    assert_eq!(s.hold_left_s, 0);
}

#[test]
fn a_restart_during_a_hold_keeps_the_hold() {
    let s = stable();
    let s = advance(Some(&s), &rd(true, (27 * H + 5 * H) as i64, 27 * H, "a"), None);
    assert_eq!(s.clock, RetentionClock::Hold);
    // The process restarts: the state comes back from the file; the same boot id, 1 h later.
    let back: Saved = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    let s = advance(Some(&back), &rd(true, (28 * H + 5 * H) as i64, 28 * H, "a"), Some(d0()));
    assert_eq!((s.clock, allowance(&s).days), (RetentionClock::Hold, 0), "a restart during a hold deletes nothing");
    assert_eq!(s.hold_left_s, 23 * H);
}

fn d0() -> NaiveDate {
    t0().date_naive()
}

#[test]
fn a_step_while_the_process_was_down_holds() {
    let s = stable();
    // The last write was at boot 25 h; the next pass after the restart: 10 min of boot time later,
    // the wall clock 2 days later.
    let s = advance(Some(&s), &rd(true, (25 * H + 600 + 2 * 86_400) as i64, 25 * H + 600, "a"), None);
    assert_eq!(s.clock, RetentionClock::Hold);
}

#[test]
fn a_hold_continues_across_a_new_boot_from_the_time_of_sync() {
    let s = stable();
    let s = advance(Some(&s), &rd(true, (27 * H + 5 * H) as i64, 27 * H, "a"), None);
    let s = run_offset(s, 27 * H, 10, 5 * H); // 14 h of hold left
    assert_eq!((s.clock, s.hold_left_s), (RetentionClock::Hold, 14 * H));
    let s = advance(Some(&s), &rd(false, 0, 30, "b"), None);
    assert_eq!((s.clock, s.hold_left_s), (RetentionClock::Unsynced, 14 * H), "unsynced first; the hold does not count down");
    let s = advance(Some(&s), &rd(false, 3600, 3 * H, "b"), None);
    assert_eq!(s.hold_left_s, 14 * H);
    let s = advance(Some(&s), &rd(true, 7200, 4 * H, "b"), None);
    assert_eq!(s.clock, RetentionClock::Hold);
    let mut s = s;
    for k in 1..=14 {
        s = advance(Some(&s), &rd(true, (7200 + k * H) as i64, 4 * H + k * H, "b"), None);
    }
    assert_eq!(s.clock, RetentionClock::Suspect, "after the hold time of synced boot clock");
}

#[test]
fn a_reboot_loop_deletes_at_most_2_age_days_in_all() {
    let mut s: Option<Saved> = None;
    let mut deleted = 0;
    for boot in 0..10 {
        let id = format!("boot{boot}");
        let mut x = advance(s.as_ref(), &rd(true, boot * 20 * 3600, 30, &id), None);
        for h in 1..=20 {
            x = advance(Some(&x), &rd(true, boot * 20 * 3600 + h * 3600, 30 + h as u64 * H, &id), None);
            let a = allowance(&x);
            deleted += a.days;
            if a.capped {
                note_capped(&mut x, a.days as usize); // what the pass reserves before the unlink
            }
        }
        s = Some(x); // power cut after 20 h, before the cap window of 24 h ends
    }
    assert_eq!(deleted, AGE_DAYS_PER_DAY);
}

#[test]
fn a_capped_day_counts_for_24_h_on_one_boot() {
    let mut s = advance(None, &rd(true, 0, 0, "a"), None);
    note_capped(&mut s, 2);
    assert_eq!(allowance(&s).days, 0);
    let s = run(s, true, 0, 23, "a");
    assert_eq!(allowance(&s).days, 0);
    let s = run(s, true, 23 * H, 1, "a");
    assert!(s.capped_at.is_empty());
}

/// Review 0448 f1: the window starts at the deletions, not at the boot. Unsynced for 23 h, then
/// 2 capped days at 23 h: none more at 24 h (a boot-time window would allow 2), the next at 47 h.
#[test]
fn the_age_cap_counts_24_h_from_the_deletions() {
    let s = advance(None, &rd(false, 0, 0, "a"), None);
    let s = run(s, false, 0, 22, "a");
    let mut s = advance(Some(&s), &rd(true, (23 * H) as i64, 23 * H, "a"), None);
    assert_eq!((s.clock, allowance(&s).days), (RetentionClock::Suspect, 2));
    note_capped(&mut s, 2);
    for h in 24..=46 {
        s = advance(Some(&s), &rd(true, (h * H) as i64, h * H, "a"), None);
        assert_eq!(allowance(&s).days, 0, "hour {h}: 2 days in the last 24 h");
    }
    let s = advance(Some(&s), &rd(true, (47 * H) as i64, 47 * H, "a"), None);
    assert!(allowance(&s).days > 0, "47 h: the days of 23 h left the window");
}

#[test]
fn a_clock_far_ahead_of_the_newest_data_keeps_the_cap_in_stable() {
    // Synced, but today is 40 days after the newest day file at open (a long stop, or NTP wrong).
    let old = t0().date_naive() - chrono::Days::new(40);
    let s = advance(None, &rd(true, 0, 0, "a"), Some(old));
    let a = s.ahead.clone().unwrap();
    assert_eq!((a.days, s.pre_step_newest_day), (40, Some(old)));
    let s = run(s, true, 0, 30, "a");
    assert_eq!(s.clock, RetentionClock::Stable);
    assert_eq!(allowance(&s), Allowance { days: AGE_DAYS_PER_DAY, capped: true });
    assert_eq!(s.ahead.unwrap().stable_s, 6 * H, "stable time counts toward AHEAD_PROTECT");
    let near = advance(None, &rd(true, 0, 0, "a"), Some(t0().date_naive() - chrono::Days::new(2)));
    assert!(near.ahead.is_none(), "2 days is no step");
}

/// Review 0448 f3: a second step while `ahead` runs keeps its D0 and its stable time, also when
/// the newest day file is one written at the wrong date.
#[test]
fn a_second_step_while_ahead_keeps_the_flag() {
    let old = t0().date_naive() - chrono::Days::new(40);
    let s = advance(None, &rd(true, 0, 0, "a"), Some(old));
    let mut s = run(s, true, 0, 30, "a");
    let before = s.ahead.clone().unwrap();
    s.last_newest_day = Some(t0().date_naive() + chrono::Days::new(1)); // a day file of the wrong clock
    let s = advance(Some(&s), &rd(true, (30 * H + 3 * H) as i64, 31 * H, "a"), None);
    assert_eq!(s.clock, RetentionClock::Hold);
    let a = s.ahead.clone().expect("the flag stays");
    assert_eq!((a.days, a.at), (before.days, before.at));
    assert!(a.stable_s >= before.stable_s, "its stable time is not reset");
    assert_eq!(s.pre_step_newest_day, Some(old), "D0 stays");
}

#[test]
fn a_back_step_holds_nothing() {
    let s = stable();
    let s = advance(Some(&s), &rd(true, (26 * H) as i64 - 86_400, 26 * H, "a"), None);
    assert_eq!(s.clock, RetentionClock::Stable);
}
