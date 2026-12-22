---
id: 0595
title: "Open follow-ups moved out of HANDOFF.md: triage, then file or drop"
status: done
priority: p3
size: s
depends:
branch: t3/task-0595
---

## Why

`HANDOFF.md` was cut on 2026-12-22. The text below had no other home that was checked. It dates from 2026-12-10..20. Tasks 0403, 0437 and 0482 are dropped, and 0516 was a later batch of nits, so some items can be done or covered already.

## Done when

- [x] Each item below is checked against the code and the open tasks: done, covered by a named task, filed, or dropped with a reason.

## Outcomes (2026-12-22)

"done" = the code or doc on master proves it. "filed" = in a new task. "covered" = added to an existing task.
"owner:" = waits for the owner, listed in task 0516. No test was run: the evidence is the code.

### Cleanup batch

| Item | Outcome | Evidence on b841f044 |
|---|---|---|
| b11 r3: "while the clock is new" | done | `crates/lw-session/src/kept.rs:196`, `locale_en.ts:1140` |
| b11 r3: count bundles by `RetentionDeletion.bundle` | done | `kept.rs:159`, `kept_tests.rs:54-65` |
| b11 r3 f2: `events.ts` counts old bundle rows | done | `src/web/ui/src/events.ts:79` |
| 0494 r1 f1: sign-in paths answer the same | done | test at `crates/lw-web/src/guest_tests.rs:371` |
| 0494 r1 f2: web-token wording | done | `docs/design/web-token.md:157-161` |
| 0494 r1 f3: cookie rule, many-address peer | done | `docs/INSTALL.md:427-437`, `docs/LIMITS.md:29` |
| 0498 r1 f2: repeater words are English only | filed 0599 | `crates/lw-core/src/analyze/mod.rs:316` |
| 0497 r1 f2, f3, f4 | done | `crates/lw-store/src/writer/clock_step.rs`, `crates/lw-run/src/background.rs`, tests in `fs_d07_clock_step.rs` (commit 5b7de041) |
| 0497: FAILURE-SCENARIOS row, future .gz, negative `gap_s` | done | commit 5b7de041; `crates/lw-store/src/lib.rs:283` |
| 0499: LIMITS rows | done | `docs/LIMITS.md:28` |
| 0496: suspend and overlap rows, threshold table | done | `docs/INCIDENT-ATTRIBUTION.md:71,206,208,302-304` |
| 0496: `a_suspend` locale text | done | `locale_en.ts:1087`, `locale_uk.ts:1086` |
| 0496: `a_suspend` in the Markdown | filed 0599 | `crates/lw-core/src/analyze/attribution/candidates.rs:200` says other words |
| 0497 r3 f1: stop budget doc | done | `crates/lw-store/src/limits.rs:8-13` |
| 0497 r3 f2: test of the timeout path | done | `fs_d07_clock_step.rs:337` |
| 0497 r3 f3 | done | CHANGELOG |
| 0502: line incident row | done | golden fixture `synthetic-host-rules` |
| 0498 r2 f1, f2: gateway-less LAN; Wi-Fi with no SSID | done | `crates/lw-run/src/target_watch.rs:93-112` |
| 0500 r1 f2: ICMP fake | done | test `a_restarted_tick_loop_keeps_the_hop_memory_of_the_run`, `crates/lw-run/src/tick/hop.rs:250` |
| 0500 r1 f3: reason of an unmeasured tick (named two times) | owner: 0516 | limit D19; needs a stored field |
| `local-k-a` and `local-k-b` snapshots | owner: 0516 | local files outside the repository; reports 0541, 0557 and 0558 say that the golden test fails on them |
| 0501 r1 f1: share by /64 | done | `share_key` in `crates/lw-web/src/serve.rs` |
| 0501: LIMITS row | done | `docs/LIMITS.md:28` |
| 0502 r1 f1: live run starts 60 s late | done | `crates/lw-run/src/tick/open_run.rs:185` |
| 0502 r1 f2: live host fault ignores other paths | done | documented as known limit D18 (the item allows it) |
| 0502 r1 f3 | done | `docs/INCIDENT-ATTRIBUTION.md:72,207` |
| 0502 r1 f4 | done | `open_run/tests.rs:292,449,450` |
| 0502 r1 f5 | done | `docs/ANALYSIS-MAP.md:323` |
| 0503 r1 f1: good with good | done | `crates/lw-core/src/classify/debounce.rs:109` |
| 0503 r1 f2: hold up to 2 x `tcp_s` | done | `classify/limits.rs:98-103` |
| 0503 r1 f3: wiring test | done | `the_live_paths_take_the_unknown_hold_from_the_tcp_period`, `crates/lw-run/src/tick/local_error_tests.rs:223` |

### Arch review, "after 1.0"

| Item | Outcome | Evidence on b841f044 |
|---|---|---|
| A f5: labelled nights, masking count | owner: 0516 | `docs/RELEASE-1.0.md:112` |
| A f6: RSS on the Pi | filed 0601 | `docs/ROADMAP.md:26,158,210` |
| B f4: target count wraps at 256 | filed 0598 | `crates/lw-run/src/tick.rs:385-386` |
| B f5: stopped-disk event | filed 0598 | `crates/lw-store/src/writer.rs:81,225,435,442` |
| B f6: `Sample::new` | covered 0488 | `pkt_delta:` in 40 files |
| B f7: heavy thread priority | owner: 0516 | `crates/lw-run/src/heavy_queue.rs:12-15`; needs a dependency |
| B f8: speed schedule in `lw-live` | covered 0488 | `crates/lw-live/src/agg.rs:112` |
| B f9: `lw-store` `lib.rs` 500 lines | done | 466 lines |
| B f10: count of a failed file | filed 0598 | `writer.rs:328-338` |
| C f5a: bufferbloat takes the RTT of all paths | owner: 0516 | `crates/lw-router/src/advice.rs:277-279`; frozen extension |
| C f5b: one-path words | done | `router_not_excluded`, `advice.rs:401` |
| C f6: advisor text via `Msg` | owner: 0516 | frozen extension |
| C f7: one minute fold | covered 0488 | `agg.rs:58` and `crates/lw-web/src/api/live_history.rs` |
| C f8: typed security note | filed 0599 | as 0498 r1 f2 |
| C f9: pack `min_tick_s` | covered 0548 | `crates/lw-support-report/src/facts.rs:161` |
| C f10: `freqToChannel` parity | covered 0537 | `src/web/ui/src/format.ts:72-79` |

### Cleanup wave

| Item | Outcome | Evidence on b841f044 |
|---|---|---|
| 0505 r1 f1, f2, f3, f4 | done | rows in `crates/lw-run/src/tick/open_run/tests.rs` (commit 53e21b9c), `local_error_tests.rs:223`, `stall_oracle/shadow.rs` (commit 0567ff38); the report half of f1 is the 0535 f2 row below |
| `measured()` everywhere | done | compare/rows.rs, compare/one_path.rs, pack_rules/wifi_only.rs |
| 0506 r1 f1: fe80 share doc | covered 0274 | `crates/lw-web/src/limits.rs:107-113` does not name it |
| 0506 r1 f2: Wi-Fi no-SSID doc | done | `target_watch.rs:93-99` |
| 0506 r1 f3: UI hides `gap_s` 0 | covered 0537 | `format.ts:328` |
| 0403 f2: `coverage_limits` field | filed 0599 | web part in 0537 |
| 0403: `cp_not_ranked` in the web | covered 0537 | `sessions.ts:127` |
| INSTALL /64 sentence | done | `docs/INSTALL.md:438-441` |

### Audit 2026-12-20

| Item | Outcome | Evidence on b841f044 |
|---|---|---|
| Probes never blocked by web load (f2, f3, f8) | filed 0601 | code named in 0601; measurement first |
| Memory and priority | filed 0601 | priority part: owner, 0516 |
| Double and unbounded scans | filed 0601 | f7 is task 0238 |

### Dropped tasks 0403, 0437, 0482, 0533, 0535 (the "first step" box of 0516)

| Item | Outcome | Evidence on b841f044 |
|---|---|---|
| 0403: `CompareReport.blinds` | owner: 0516 | `crates/lw-core/src/compare.rs:194`; output format |
| 0403: named constant for `overlap_needed_s` | dropped | the name is gone from `crates/lw-core/src` |
| 0403: step name in `scripts/ci.sh` | owner: 0516 | CI file |
| 0403: self-test of the threshold check | done | `tools/check-thresholds.py:195` |
| 0403: `measured()` in coverage, single, compare | done | `analyze/coverage.rs:23`, `verdict/single.rs:55` |
| 0403: 0401 r1 f2, the Now view counts from the newest 100 | done | `now.ts:231` reads `network_episodes_total` |
| 0403: 0412 r2 f2, short pieces of one event | filed 0599 | `crates/lw-core/src/compare/cluster.rs` |
| 0437 item 10: two DHCP server sources | filed 0598 | `crates/lw-run/src/background.rs:52` |
| 0437 items 1-9 | done | 1 `crates/lw-notify/src/on.rs:86`; 2 `crates/lw-run/src/lib.rs:164`; 3 `events.ts:36,48`; 4 `vc.live_host_stalled` in `locale_uk.ts`; 5 `EVIDENCE-AND-CANARY.md:97`; 6 `rtnl_task.rs:54`; 7 `rtnl_events/tests.rs:229`; 8 `run_counters_tests.rs:6`; 9 `session_run.rs:307` |
| 0482: harness comment | done | `crates/lw-run/src/tick/paths.rs:110` |
| 0482: own bad ticks reach the debounce | done | test at `crates/lw-run/src/tick/on_time.rs:65` |
| 0482: a lost mark is silent | filed 0598 | `mark_intake.rs:118-124`: the sink reports a closed store, not a full queue (:300-305); the waiting triggers are in memory only |
| 0482: `analyze --lang` | owner: 0516 | new CLI flag |
| 0533 f1 | filed 0599 | `sessions.rs:98`, `site.rs:191` |
| 0533 f2, f3, f4 | filed 0599 | `incident_rows.rs:118`, `i18n/ask.rs:73,161`, `dbm.rs:29` |
| 0533 f5 | covered 0537 | `sessions.ts:146` |
| 0535 f2 | filed 0598 | `open_run/tests.rs:311` checks the live run only |
| 0535 f3: changelog references | covered 0274 | CHANGELOG lines 98 and 118 |
| 0535 f5, f6 | filed 0598 | `protect.rs:27-30`, `redact.rs:244,281` |
| 0535: negative `gap_s` | done | `crates/lw-store/src/lib.rs:283` |
| 0535: D19 | owner: 0516 | same as 0500 r1 f3 |
| 0535 f4: globs in the brief template | done | `docs/process/coordinator.md:149` |

## Moved text (verbatim)


Follow-ups for the cleanup batch (0403, 0437, 0482): b11 r3: "while the clock is new" still in kept.rs:193 (Msg f_retention_age_waits_slow), its locale key and lw-check -> "newly synced" everywhere; kept.rs:66-70 count bundles by `RetentionDeletion.bundle`, not by `bundle_*` rule names.; events.ts:70 also count `bundle_age`/`bundle_share` rows without the field as bundles (lab dev-build events, b11 r3 f2). 0494 r1 (reviews/2026-12-10-0494-claude-opus-5-5.md): f1 test that the sign-in paths answer the same for owner, guest and stale cookie; f2 web-token.md:158 wording; f3 INSTALL.md:350 and LIMITS.md: cookie rule and the unbounded many-address peer. 0498 r1 f2: repeater words EN only in ev.detail (needs the typed security note, arch C f8; after 1.0). 0497 r1 f2 (left day file stays plain after a 2+ day forward step), f3 (one extra heartbeat after a stall), f4 (1-day step goes to D+1 file); worker: FAILURE-SCENARIOS D-row for fs_d07 clock step, protect.rs future .gz never deleted by age (bounded, not filling), negative gap_s. 0499 LIMITS rows (report-0499.md "## LIMITS": MAX_CONNECTIONS 64, HEADER_READ_TIMEOUT 10 s, LimitNOFILE 4096). 0496: docs/INCIDENT-ATTRIBUTION.md suspend and overlap rows, threshold table; a_suspend locale text. 0497 r3 (reviews/2026-12-10-0497-claude-opus-5-5-r3.md): f1 CLOSE_COMPRESS_WAIT stop-budget doc in lw-store limits.rs:8; f2 test for the claim_for_append timeout path (DroppedRecords); f3 done in CHANGELOG. 0502: synthetic-three-paths line incident row. 0498 r2: f1 Unknown arm of target_watch.rs:106 also needs the subnet compare (gateway-less LAN to another gateway-less LAN gives a false high alert); f2 Wi-Fi target with no SSID never checks a rogue DHCP-gateway. 0500 r1: f2 hop-memory test needs an ICMP fake (CI host has no ping permission), f3 keep the reason of an unmeasured IPv4 tick (count field or one host event). local-k-a/b snapshots stale on master (coverage keys): refresh after rc.1. 0501 r1 f1: per-IP share by IPv6 /64. 0501 LIMITS row (report-0501.md "## LIMITS line": per-address share 32 of 64, body timeout 10 s, no response write timeout). 0502 r1 (reviews/2026-12-10-0502-claude-opus-5-5.md): f1 live run past the 60 s bound starts 60 s late (keep since at run start, or known limit); f2 live host_fault ignores other failing paths (known limit D18 or pass "another path bad" into RunFacts); f3 INCIDENT-ATTRIBUTION.md row 72 "at most 60 s" + DRIVER_RESET_RECOVER_MAX_S threshold row; f4 5 s tick rows 60/65 s; f5 blank line before "Count" in ANALYSIS-MAP. synthetic-three-paths line incident row. 0503 r1 (reviews/2026-12-10-0503-claude-opus-5-5.md): f1 is_recovery also counts good with good from mid-run Unknown (ok/degraded line stays unknown); f2 hold up to 2 x tcp_s (cap or doc); f3 live wiring test with non-default Intervals.

After 1.0 from the arch review (.git/handover/arch-review-{A,B,C}.md): A f5 labelled nights + masking count, f6 Pi RSS; B f4 target count limits (u8 wrap), f5 stopped-disk event, f6 Sample::new, f7 heavy nice, f8 lw-live speed schedule, f9 lw-store lib.rs 500/500, f10 fail_file count; C f5 advisor bufferbloat wired RTT + one-path words, f6 advisor via Msg, f7 one minute fold, f8 typed security note, f9 pack min_tick_s, f10 freqToChannel parity. Cheap ones (B f4, B f5, C f9) may join the cleanup batch. From the cleanup wave: 0505 r1 f1 stall after a reset keeps the live run start (check vs report), f2 5 s start row, f3 Paths::new wiring test, f4 stall_oracle comment; measured() also in compare/rows.rs, compare/one_path.rs, pack_rules/wifi_only.rs; 0506 r1 f1 link-local fe80 share doc, f2 Wi-Fi no-SSID doc, f3 UI hides gap_s 0; 0403 f2 report coverage_limits field; 0403 cp_not_ranked; INSTALL.md /64 share sentence; 0500 r1 f2 ICMP fake, f3 reason of an unmeasured tick.

Audit 2026-12-20, groups not filed yet (each needs a measurement on the Pi first): probes never blocked by web load (perf f2, f3, f8, Opus 1); memory and priority (arena, one heavy thread, cgroup window, nice); double and unbounded scans.

## How to check

Each item of the moved text has an outcome in this file.
