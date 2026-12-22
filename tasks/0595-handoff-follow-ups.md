---
id: 0595
title: "Open follow-ups moved out of HANDOFF.md: triage, then file or drop"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

`HANDOFF.md` was cut on 2026-12-22. The text below had no other home that was checked. It dates from 2026-12-10..20. Tasks 0403, 0437 and 0482 are dropped, and 0516 was a later batch of nits, so some items can be done or covered already.

## Done when

- [ ] Each item below is checked against the code and the open tasks: done, covered by a named task, filed, or dropped with a reason.

## Moved text (verbatim)


Follow-ups for the cleanup batch (0403, 0437, 0482): b11 r3: "while the clock is new" still in kept.rs:193 (Msg f_retention_age_waits_slow), its locale key and lw-check -> "newly synced" everywhere; kept.rs:66-70 count bundles by `RetentionDeletion.bundle`, not by `bundle_*` rule names.; events.ts:70 also count `bundle_age`/`bundle_share` rows without the field as bundles (lab dev-build events, b11 r3 f2). 0494 r1 (reviews/2026-12-10-0494-claude-opus-5-5.md): f1 test that the sign-in paths answer the same for owner, guest and stale cookie; f2 web-token.md:158 wording; f3 INSTALL.md:350 and LIMITS.md: cookie rule and the unbounded many-address peer. 0498 r1 f2: repeater words EN only in ev.detail (needs the typed security note, arch C f8; after 1.0). 0497 r1 f2 (left day file stays plain after a 2+ day forward step), f3 (one extra heartbeat after a stall), f4 (1-day step goes to D+1 file); worker: FAILURE-SCENARIOS D-row for fs_d07 clock step, protect.rs future .gz never deleted by age (bounded, not filling), negative gap_s. 0499 LIMITS rows (report-0499.md "## LIMITS": MAX_CONNECTIONS 64, HEADER_READ_TIMEOUT 10 s, LimitNOFILE 4096). 0496: docs/INCIDENT-ATTRIBUTION.md suspend and overlap rows, threshold table; a_suspend locale text. 0497 r3 (reviews/2026-12-10-0497-claude-opus-5-5-r3.md): f1 CLOSE_COMPRESS_WAIT stop-budget doc in lw-store limits.rs:8; f2 test for the claim_for_append timeout path (DroppedRecords); f3 done in CHANGELOG. 0502: synthetic-three-paths line incident row. 0498 r2: f1 Unknown arm of target_watch.rs:106 also needs the subnet compare (gateway-less LAN to another gateway-less LAN gives a false high alert); f2 Wi-Fi target with no SSID never checks a rogue DHCP-gateway. 0500 r1: f2 hop-memory test needs an ICMP fake (CI host has no ping permission), f3 keep the reason of an unmeasured IPv4 tick (count field or one host event). local-k-a/b snapshots stale on master (coverage keys): refresh after rc.1. 0501 r1 f1: per-IP share by IPv6 /64. 0501 LIMITS row (report-0501.md "## LIMITS line": per-address share 32 of 64, body timeout 10 s, no response write timeout). 0502 r1 (reviews/2026-12-10-0502-claude-opus-5-5.md): f1 live run past the 60 s bound starts 60 s late (keep since at run start, or known limit); f2 live host_fault ignores other failing paths (known limit D18 or pass "another path bad" into RunFacts); f3 INCIDENT-ATTRIBUTION.md row 72 "at most 60 s" + DRIVER_RESET_RECOVER_MAX_S threshold row; f4 5 s tick rows 60/65 s; f5 blank line before "Count" in ANALYSIS-MAP. synthetic-three-paths line incident row. 0503 r1 (reviews/2026-12-10-0503-claude-opus-5-5.md): f1 is_recovery also counts good with good from mid-run Unknown (ok/degraded line stays unknown); f2 hold up to 2 x tcp_s (cap or doc); f3 live wiring test with non-default Intervals.

After 1.0 from the arch review (.git/handover/arch-review-{A,B,C}.md): A f5 labelled nights + masking count, f6 Pi RSS; B f4 target count limits (u8 wrap), f5 stopped-disk event, f6 Sample::new, f7 heavy nice, f8 lw-live speed schedule, f9 lw-store lib.rs 500/500, f10 fail_file count; C f5 advisor bufferbloat wired RTT + one-path words, f6 advisor via Msg, f7 one minute fold, f8 typed security note, f9 pack min_tick_s, f10 freqToChannel parity. Cheap ones (B f4, B f5, C f9) may join the cleanup batch. From the cleanup wave: 0505 r1 f1 stall after a reset keeps the live run start (check vs report), f2 5 s start row, f3 Paths::new wiring test, f4 stall_oracle comment; measured() also in compare/rows.rs, compare/one_path.rs, pack_rules/wifi_only.rs; 0506 r1 f1 link-local fe80 share doc, f2 Wi-Fi no-SSID doc, f3 UI hides gap_s 0; 0403 f2 report coverage_limits field; 0403 cp_not_ranked; INSTALL.md /64 share sentence; 0500 r1 f2 ICMP fake, f3 reason of an unmeasured tick.

Audit 2026-12-20, groups not filed yet (each needs a measurement on the Pi first): probes never blocked by web load (perf f2, f3, f8, Opus 1); memory and priority (arena, one heavy thread, cgroup window, nice); double and unbounded scans.

## How to check

Each item of the moved text has an outcome in this file.
