//! Task 0343: the rows of the state table (`tasks/0343-overrun-hold-on-a-shown-outage.md`).
//! Debounce 3 (settle 4, cap 9), `min_outage_s` 10 unless a row says otherwise.

use super::*;

const OK_V: Verdict = Verdict::AllOk;
/// `UP_DEAD` ticks in a run that also has `DEAD` ticks: the router answered in a part of the bad
/// ticks only, so the run proves no layer beyond the router (ADR 0027).
const UP: Verdict = Verdict::RouterOrBeyond;
const HS: &str = "outage:router_problem:host_stalled";
const U: &str = "outage:router_problem";
const REC: &str = "outage:recovery";

/// `parts` in order, each part `n` times over.
pub(super) fn seq(parts: &[(&[T], usize)]) -> Vec<T> {
    parts.iter().flat_map(|(p, n)| p.repeat(*n)).collect()
}

/// Checks the shown verdict and stall mark of every tick: `spans` are `(from, verdict, mark)`,
/// each up to the next span or the end.
fn shown(id: &str, run: &Run, spans: &[(usize, Verdict, bool)]) {
    let want: Vec<(Verdict, bool)> = (0..run.shown.len())
        .map(|i| spans.iter().rev().find(|(from, ..)| *from <= i).map_or((OK_V, false), |(_, v, m)| (*v, *m)))
        .collect();
    for (i, (got, want)) in run.shown.iter().zip(&want).enumerate() {
        assert_eq!(got, want, "{id}: tick {i}: {:?}", run.shown);
    }
}

pub(super) fn alerts(id: &str, run: &Run, want: &[(usize, &str, bool)]) {
    let got: Vec<(usize, &str, bool)> = run.alerts_at.iter().map(|(i, k, u)| (*i, k.as_str(), *u)).collect();
    assert_eq!(got, want, "{id}");
}

#[test]
fn r1_a_stall_after_an_outage_on_time_reaches_the_cap_with_the_mark() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL, OK, OK], 10)]));
    shown("R1", &run, &[(0, OK_V, false), (2, RP, false), (15, RP, true)]);
    alerts("R1", &run, &[(15, HS, false)]);
}

#[test]
fn r2_good_ticks_and_late_ticks_in_turn_after_an_outage_send_no_urgent_alert() {
    let run = live(3, &seq(&[(&[OK], 10), (&[DEAD], 3), (&[OK, STALL], 15)]));
    shown("R2", &run, &[(0, OK_V, false), (12, RP, false), (23, RP, true)]);
    alerts("R2", &run, &[(23, HS, false)]);
}

#[test]
fn r3_a_periodic_outage_after_a_late_good_tick_shows_on_time() {
    for n in [10, 8] {
        let run = live(3, &seq(&[(&[LATE_OK], 1), (&[DEAD, DEAD, DEAD, DEAD, STALL], n)]));
        shown("R3", &run, &[(0, OK_V, false), (3, RP, false)]);
        alerts("R3", &run, &[(13, U, true)]);
    }
}

#[test]
fn r4_late_good_ticks_do_not_fill_the_cap_for_a_later_outage() {
    let run = live(3, &seq(&[(&[LATE_OK, OK, OK, OK], 12), (&[DEAD, DEAD, DEAD, DEAD, STALL], 8)]));
    shown("R4", &run, &[(0, OK_V, false), (50, RP, false)]);
    alerts("R4", &run, &[(60, U, true)]);
}

#[test]
fn r5_a_long_tick_and_the_tick_after_it_do_not_hide_an_outage() {
    let run = live(3, &seq(&[(&[LONG, AFTER, DEAD, DEAD, DEAD, DEAD], 12)]));
    shown("R5", &run, &[(0, OK_V, false), (4, RP, false)]);
    alerts("R5", &run, &[(14, U, true)]);
}

/// Task 0362 changed the alert tick: the outage time counts from the start of the bad run (2),
/// not from the layer change (9). Approved table: u @19.
#[test]
fn r6_a_layer_change_inside_a_periodic_outage_keeps_the_urgent_alert() {
    let run = live(3, &seq(&[(&[DEAD], 6), (&[STALL, UP_DEAD, UP_DEAD, UP_DEAD, UP_DEAD], 6)]));
    shown("R6", &run, &[(0, OK_V, false), (2, RP, false), (9, UP, false)]);
    alerts("R6", &run, &[(12, "outage:router_or_beyond", true)]);
}

/// Since review 0343 r1 neon f3 the scan tick does not end the run of late ticks (D3): the
/// 6th late tick (tick 6) is past the hold and gets the mark. Approved table: mark from 9,
/// hs @19.
#[test]
fn r7_failures_of_our_own_scan_between_late_ticks_are_no_evidence() {
    let run = live(3, &seq(&[(&[STALL, STALL, STALL, SCAN], 10)]));
    shown("R7", &run, &[(0, OK_V, false), (6, RP, true)]);
    alerts("R7", &run, &[(16, HS, false)]);
}

#[test]
fn r8_one_bad_tick_on_time_in_an_open_window_sends_no_alert() {
    let input = [DEAD, DEAD, DEAD, STALL, OK, OK, STALL, OK, OK, STALL, OK, DEAD];
    let run = live(3, &[&input[..], &[OK; 10]].concat());
    shown("R8", &run, &[(0, OK_V, false), (2, RP, false), (14, OK_V, false)]);
    alerts("R8", &run, &[]);
}

#[test]
fn r9_one_bad_tick_on_time_in_a_marked_stall_sends_no_urgent_alert() {
    let run = live(3, &seq(&[(&[STALL, STALL, STALL, OK, OK], 6), (&[STALL], 3), (&[DEAD], 1), (&[OK], 10)]));
    shown("R9", &run, &[(0, OK_V, false), (9, RP, true), (36, OK_V, true), (37, OK_V, false)]);
    alerts("R9", &run, &[(19, HS, false), (36, REC, false)]);
}

#[test]
fn r10_two_sparse_late_ticks_keep_an_outage_on_time_and_its_start() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 1), (&[DEAD], 4), (&[STALL], 1), (&[DEAD], 20)]));
    shown("R10", &run, &[(0, OK_V, false), (2, RP, false)]);
    alerts("R10", &run, &[(12, U, true)]);
    assert!(run.outage_since[2..].iter().all(|s| *s == 2), "R10: {:?}", run.outage_since);
}

#[test]
fn r11_a_periodic_late_tick_does_not_mark_an_outage_on_time() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL, DEAD, DEAD, DEAD, DEAD], 10)]));
    shown("R11", &run, &[(0, OK_V, false), (2, RP, false)]);
    alerts("R11", &run, &[(12, U, true)]);
}

#[test]
fn r12_the_mark_of_a_long_stall_clears_inside_a_periodic_outage() {
    let run = live(3, &seq(&[(&[STALL], 6), (&[DEAD, DEAD, DEAD, DEAD, STALL], 10)]));
    shown("R12", &run, &[(0, OK_V, false), (5, RP, true), (11, RP, false)]);
    alerts("R12", &run, &[(21, U, true)]);
    assert_eq!(run.outage_since[11], 11, "R12: {:?}", run.outage_since);
}

#[test]
fn r13_a_long_stall_inside_a_confirmed_outage_gets_the_mark() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL], 8), (&[DEAD], 20)]));
    shown("R13", &run, &[(0, OK_V, false), (2, RP, false), (10, RP, true), (17, RP, false)]);
    alerts("R13", &run, &[(12, HS, false), (27, U, true)]);
}

#[test]
fn r14_no_urgent_alert_from_late_ticks_or_from_good_ticks_after_them() {
    let run = live_with(3, &seq(&[(&[DEAD], 3), (&[STALL], 5), (&[OK], 6)]), 5);
    shown("R14", &run, &[(0, OK_V, false), (2, RP, false), (10, OK_V, false)]);
    alerts("R14", &run, &[]);
}

const WIFI: &str = "outage:wifi_problem";

/// Review 0343 r1 Opus f1: a stall makes the debounced `eth0` bad. The confirmed Wi-Fi outage
/// must not show the router layer of the stall on the first ticks on time after it (fewer than
/// `d` evidence ticks); the urgent Wi-Fi alert comes at the master tick.
#[test]
fn r19_a_confirmed_outage_does_not_show_a_layer_that_a_stall_made() {
    let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    let run =
        live(3, &seq(&[(&[WIFI_DEAD], 5), (&[STALL, STALL, STALL, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD, WIFI_DEAD], 10)]));
    shown("R19", &run, &[(0, OK_V, false), (2, wifi, false)]);
    alerts("R19", &run, &[(12, WIFI, true)]);
}

/// Review 0343 r1 neon f2: the same with fewer ticks on time between the stalls: the
/// debounced `eth0` never recovers on time, and the router layer never shows without the
/// mark. The ticks on time never give `d` evidence ticks in a row, so at the cap of R23
/// (tick 12) the held Wi-Fi layer shows with the mark and stays (owner 2026-12-07): no
/// router layer, no verdict change, one alert that names the host.
#[test]
fn r20_a_periodic_stall_in_a_wifi_outage_never_shows_the_router_layer() {
    let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 10)]));
    shown("R20", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true)]);
    alerts("R20", &run, &[(12, "outage:wifi_problem:host_stalled", false)]);
}

/// Review 0343 r1 neon f1: a wired path with carrier and no address takes part, but it is not
/// comparable (`PathState::is_comparable`): it is no evidence. R14 on `wlo1`.
#[test]
fn r21_a_wired_path_without_an_address_is_no_evidence() {
    let input: Vec<T> = seq(&[(&[DEAD], 3), (&[STALL], 5), (&[OK], 6)]).into_iter().map(T::eth_no_ip).collect();
    let run = live_with(3, &[vec![OK.eth_no_ip(); 10], input].concat(), 5);
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R21: {:?}", run.alerts_at);
}

/// Review 0343 r1 neon f3: our own scan between two stalls is no tick on time (D3): the late
/// ticks around it count as one run, and the run past the hold gets the mark. No urgent alert.
#[test]
fn r22_our_own_scan_does_not_break_a_run_of_late_ticks() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL], 5), (&[SCAN], 1), (&[STALL], 5), (&[DEAD], 1)]));
    shown("R22", &run, &[(0, OK_V, false), (2, RP, false), (9, RP, true)]);
    alerts("R22", &run, &[(12, HS, false)]);
}

/// R23 (coordinator 2026-12-07, review 0343 r1 neon f3 second part): one tick on time between
/// stalls of 5 late ticks. Late ticks hold a confirmed outage only up to the cap after its last
/// run of `d` evidence ticks; then the mark comes, as on master.
#[test]
fn r23_a_confirmed_outage_held_by_stalls_reaches_the_cap_with_the_mark() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[STALL, STALL, STALL, STALL, STALL, DEAD], 10)]));
    shown("R23", &run, &[(0, OK_V, false), (2, RP, false), (12, RP, true)]);
    alerts("R23", &run, &[(12, HS, false)]);
}

/// R24 (rule 9, coordinator 2026-12-07, review 0343 r1 neon f4): a tick of our own speed test
/// ends a run of evidence ticks, as it ends the candidate of `PathClassifier::feed`. Two bad
/// ticks on time, our tick, one bad tick: no `d` evidence ticks in a row, the stall is held.
#[test]
fn r24_our_own_tick_ends_a_run_of_evidence_ticks() {
    let run = live(3, &seq(&[(&[STALL], 3), (&[DEAD], 2), (&[SPEEDTEST_DEAD], 1), (&[DEAD], 1), (&[OK], 4)]));
    shown("R24", &run, &[(0, OK_V, false)]);
    alerts("R24", &run, &[]);
}

/// R25 (coordinator 2026-12-07, review 0343 r1 neon f1 edge): two wired paths both without an
/// address. No path is comparable, and the verdict names the router (`verdict_of`, every path
/// lacks link): the failure on time is evidence, as on master (urgent alert @12).
#[test]
fn r25_every_wired_path_without_an_address_is_evidence() {
    let wired = [("eth0", IfaceRole::Ethernet), ("eth1", IfaceRole::Ethernet)];
    let run = live_on(&wired, 3, &[OK.eth_no_ip(); 20], 10);
    shown("R25", &run, &[(0, OK_V, false), (2, RP, false)]);
    alerts("R25", &run, &[(12, U, true)]);
}

/// R26 (review 0343 r2 Opus f1 = neon f1): our own ticks hold a confirmed outage with no
/// cap while no late tick came (D4, master): no mark, the urgent alert at the master tick.
#[test]
fn r26_own_ticks_without_a_late_tick_do_not_reach_the_weak_cap() {
    let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[SCAN], 6), (&[WIFI_DEAD], 10)]));
    shown("R26 scan", &run, &[(0, OK_V, false), (2, wifi, false)]);
    alerts("R26 scan", &run, &[(12, WIFI, true)]);
    let run = live(3, &seq(&[(&[DEAD], 3), (&[SPEEDTEST_DEAD], 9), (&[DEAD], 6)]));
    shown("R26 speed test", &run, &[(0, OK_V, false), (2, RP, false)]);
    alerts("R26 speed test", &run, &[(12, U, true)]);
}

/// R20b (review 0343 r2 neon f3, owner 2026-12-07): a blip of evidence after the weak cap. The
/// held Wi-Fi layer stays with the mark until `d` evidence ticks in a row confirm a layer; the
/// router layer of the stall never shows.
#[test]
fn r20b_the_marked_wifi_layer_stays_until_evidence_confirms_a_layer() {
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 2), (&[WIFI_DEAD], 20)]));
    let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    // The marked layer at the weak cap (12); `d` evidence ticks confirm it at 14; the mark
    // clears after 5 ticks on time (17); the urgent alert 10 s later.
    shown("R20b", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true), (17, wifi, false)]);
    alerts("R20b", &run, &[(12, "outage:wifi_problem:host_stalled", false), (27, WIFI, true)]);
}

/// R27 (review 0343 r2 neon f2): `eth0` recovers while our speed test makes `wlo1` fail. The
/// recovery of a confirmed outage on our own tick shows at once, as in the window.
#[test]
fn r27_a_recovery_on_our_own_tick_shows_at_once() {
    let run = live(3, &seq(&[(&[ETH_DEAD], 3), (&[SPEEDTEST_WIFI_DEAD], 10)]));
    let wired = classify::verdict(&[(IfaceRole::Wifi, PathState::Ok), (IfaceRole::Ethernet, PathState::LanDown)], false);
    shown("R27", &run, &[(0, OK_V, false), (2, wired, false), (5, OK_V, false)]);
    alerts("R27", &run, &[]);
}

/// R28 (review 0343 r2 neon f4): every path lacks link, but `wlo1` lost it under our scan. An
/// own path never makes the tick evidence: no urgent alert after the stall.
#[test]
fn r28_every_path_without_link_under_our_scan_is_no_evidence() {
    let run = live(3, &seq(&[(&[STALL.eth_no_ip()], 3), (&[SCAN_LINK_DOWN], 20)]));
    shown("R28", &run, &[(0, OK_V, false), (9, Verdict::SinglePath, true)]);
    alerts("R28", &run, &[(19, "outage:single_path:host_stalled", false)]);
}

/// R29 (review 0343 r3 neon f1): the host stays late after the weak cap pinned the Wi-Fi layer,
/// and every path recovers. `AllOk` ends the pin (rule 28): the late recovery takes the path of
/// a late tick without a pin, and the recovery message goes.
#[test]
fn r29_a_late_recovery_ends_the_pin() {
    let run = live(3, &seq(&[(&[WIFI_DEAD], 3), (&[STALL], 3), (&[WIFI_DEAD, WIFI_DEAD, STALL], 2), (&[WIFI_DEAD], 1), (&[LATE_OK], 100)]));
    let wifi = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::Ok)], false);
    // The late ticks start at 13; the sixth one in a row (18) passes `MAX_HELD_OVERRUN_TICKS`
    // and shows the verdict of the tick. The mark stays: no tick on time clears it.
    shown("R29", &run, &[(0, OK_V, false), (2, wifi, false), (12, wifi, true), (18, OK_V, true)]);
    alerts("R29", &run, &[(12, "outage:wifi_problem:host_stalled", false), (18, REC, false)]);
}

#[test]
fn r16_the_tight_pair_after_a_stall_does_not_show() {
    let run = live(3, &seq(&[(&[STALL], 3), (&[DEAD], 2), (&[OK], 6)]));
    shown("R16", &run, &[(0, OK_V, false)]);
    alerts("R16", &run, &[]);
}

/// Task 0362: the layer changes every 4 ticks (`DEAD` makes the router layer, `UP_DEAD` the
/// open layer "router or beyond"), so no verdict lasts `min_outage_s`. The outage time counts from the start of
/// the bad run across the layer changes: one urgent alert, 10 s after the run began, with the
/// layer of its tick. Before: no alert at all.
#[test]
fn r30_an_outage_whose_layer_changes_still_sends_its_alert() {
    let run = live(3, &seq(&[(&[DEAD, DEAD, DEAD, DEAD, UP_DEAD, UP_DEAD, UP_DEAD, UP_DEAD], 5)]));
    // The router layer from 2, then each layer for 4 ticks (`d - 1` ticks after its input).
    let spans: Vec<_> =
        [(0, OK_V, false)].into_iter().chain((0..10).map(|k| (2 + 4 * k, if k % 2 == 0 { RP } else { UP }, false))).collect();
    shown("R30", &run, &spans);
    alerts("R30", &run, &[(12, U, true)]);
}

/// Task 0363: a flapping outage on time (`DEAD`, `OK` in turn) with one late tick in 5. A good
/// tick ends the confirmation, so each late tick opens a settle window. In the window, `d`
/// evidence ticks of the held layer (not in a row) confirm it again, so the window never reaches
/// its cap: no stall mark, and the urgent alert at the first such confirmation after 10 s.
/// Before: the cap at tick 19 set the mark for ever, and no urgent alert went.
#[test]
fn r31_a_flapping_outage_with_sparse_late_ticks_sends_its_urgent_alert() {
    let run = live(3, &seq(&[(&[DEAD], 5), (&[STALL, DEAD, OK, DEAD, OK], 10)]));
    shown("R31", &run, &[(0, OK_V, false), (2, RP, false)]);
    alerts("R31", &run, &[(16, U, true)]);
}

/// Review 0364 r1 neon f1 (a): most ticks of the window are late, with one evidence tick after
/// each stall. Evidence ticks that are fewer than the late ticks of the window do not confirm
/// the outage (rule 31b): the window reaches its cap and pins the held layer with the mark.
#[test]
fn r32_sparse_evidence_between_long_stalls_does_not_confirm_the_window() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[OK], 1), (&[STALL], 5), (&[DEAD, STALL], 2), (&[DEAD], 1)]));
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R32: {:?}", run.alerts_at);
    alerts("R32", &run, &[(13, HS, false)]);
}

/// Review 0364 r1 neon f1 (b): two late ticks for each evidence tick (67 % late).
/// The window holds ticks 4-12 (9, the cap); the late tick 13 pins the held layer with the mark,
/// as before task 0363 (traced; the review said @12).
#[test]
fn r33_one_evidence_tick_per_two_late_ticks_does_not_confirm_the_window() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[OK], 1), (&[STALL, STALL, DEAD], 5)]));
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R33: {:?}", run.alerts_at);
    alerts("R33", &run, &[(13, HS, false)]);
}

/// Review 0364 r2 neon F1 (a): one evidence tick after each late tick (50 % late). Evidence ticks
/// that are not more than the late ticks of the window do not confirm (rule 31b): the stall
/// mark shows as before task 0363.
#[test]
fn r34_one_evidence_tick_per_late_tick_does_not_confirm_the_window() {
    let run = live(3, &seq(&[(&[DEAD], 3), (&[OK], 1), (&[STALL, DEAD], 5)]));
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R34: {:?}", run.alerts_at);
    alerts("R34", &run, &[(13, HS, false)]);
}

/// Review 0364 r2 neon F1 (b): a stall tail with a good tick after it (late, bad, good).
#[test]
fn r35_a_stall_tail_and_a_good_tick_do_not_confirm_the_window() {
    let run = live(3, &seq(&[(&[DEAD], 4), (&[OK], 1), (&[STALL, DEAD, OK], 4)]));
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R35: {:?}", run.alerts_at);
    alerts("R35", &run, &[(14, HS, false)]);
}

/// Review 0364 r2 neon F1 (c): long stalls, each followed by stall tails in turn with late ticks.
/// Before the fix the window confirmed at 14 and the mark never came.
#[test]
fn r36_stall_tails_after_long_stalls_mark_the_host_stall() {
    let block: &[(&[T], usize)] = &[(&[STALL], 5), (&[OK, STALL, DEAD, STALL, DEAD, STALL, DEAD], 1)];
    let mut ticks = seq(&[(&[DEAD], 3)]);
    ticks.extend(seq(block).repeat(2));
    let run = live(3, &ticks);
    assert!(run.alerts_at.iter().all(|(.., urgent)| !urgent), "R36: {:?}", run.alerts_at);
    alerts("R36", &run, &[(18, HS, false)]);
    assert!(run.stall_view[18], "R36: the host stall shows from 18");
}
