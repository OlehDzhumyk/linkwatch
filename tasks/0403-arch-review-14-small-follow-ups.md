---
id: 0403
title: Arch review 14 small follow-ups (docs rows, one not-ranked string, drop blinds, OnTimePath test)
status: dropped
priority: p3
size: s
depends: 
branch:
---

## Why

Arch review 14 (.git/handover/1-0-arch-review-14.md): f4 stale docs (`docs/DIAGNOSTICS-METHODS.md:153,158` M15 not shown done; `docs/ANALYSIS-MAP.md:96` driver-reset row lacks HOST_NEAR_BEFORE_S and the live user; `:164` Observer Trust row lacks compare trust.rs and pack_rules/wifi_only.rs readers); S3/f5 "not ranked" text in 3 places; S2 `CompareReport.blinds` is read by no surface; S4/f8 `on_time.rs:52-57` re-tests Debounce. Kind: cleanup. Model: Sonnet.

## Done when

- [x] Docs rows of f4 match the code.
- [ ] (after 1.0: overlaps the 0504 and 0505 files) One Msg `cp_not_ranked` used by Markdown, pack and web (tMsg); `cmp.not_ranked` deleted.
- [ ] `CompareReport.blinds` deleted (bindings, api-fields: say if the compat check needs an owner yes).
- [x] OnTimePath test keeps only the late-skip assertions.
- [x] 0398 r2 f1: the comment at crates/lw-core/src/verdict/tests/nothing_measured.rs:99 describes the rule of round 2 (no per-path share).
- [ ] 0312 nits: a named constant for overlap_needed_s, a clear step name in scripts/ci.sh, self-test cases for the threshold check.
- [ ] 0313 f1: one `IfaceReport::measured()` rule used by analyze/coverage.rs:14 and verdict/single.rs:53.
- [ ] (after 1.0: needs a coverage_limits field in the report API) 0313 f2: the web report view shows the one-path and 30-day limit lines (src/web/ui/src/report.ts:162).
      The field goes in crates/lw-core/src/analyze/export.rs `ReportWithHeadline` and a binding;
      the UI must not count the measured paths itself.
- [x] 0313 f3: locale_uk.ts:859 "самого" -> "цього".
- [ ] 0401 r1 f2: the Now view counts from the 100 newest episodes only; the server sends the count (src/web/ui/src/now.ts:135).
- [x] Arch 15 f1: docs/CONTRACTS.md:65-79 (probe API takes IpAddr, ipv6_unsupported, probe_ttl not public, the config check that refuses IPv6 targets) and docs/ARCHITECTURE.md:36, :133, :228 match 0235.
- [ ] Arch 15 f2: the "path measured" rule also at compare.rs:135 uses `IfaceReport::measured()`.
- [x] 0412: docs/INCIDENT-ATTRIBUTION.md:351-355 (M15) says a polluted point that failed takes no part in an incident that a clean point saw.
- [x] 0392: docs/design/0371-stall-hold.md sections 7-8 name PathSet::feed and stall_oracle/reference.rs (no frozen step, no KeepWeak); tick/verdict_input_tests.rs uses PathSet::feed instead of hand-made note_link states.
      (Docs half done on t3/w89-batch5; verdict_input_tests.rs on t3/w93-batch6.)
- [x] 0397 r1 f1: a candidates.rs table row at the window start minus 1 ms.
- [x] 0392 r1 f1-f3: stall_oracle module comment says what the oracle no longer guards (live hold and alert); speedtest_tests.rs uses PathSet::feed.
- [ ] 0412 r2 f2: merge short not_confirmed pieces of one polluted event (for example 2395-2398 s) or name them as one in the detail.

Part A done on t3/w89-batch5: f4 docs rows, Arch 15 f1 docs, 0412 doc, 0392 doc (sections 7-8
only), 0398 r2 f1 comment, 0397 r1 f1 row.
- [x] 0403 r1 f1: docs/ARCHITECTURE.md:36 (P9 row): `discover_isp_hop` gives `None` and a warning, not `ipv6_unsupported`.
- [x] 0403 r1 f3: docs/CONTRACTS.md:101 names `resolvers.rs` for `resolv_conf_servers`.

Part B done on t3/w93-batch6: OnTimePath test, 0392 verdict_input_tests.rs, 0392 r1 f1-f3
(f2: no fix), 0403 r1 f1 and f3; also the ratchet `test-sleep` fault (b3_readiness_open.rs,
start_check/tests.rs).

## How to check

`ak check fast`; full CI; UI check and build.

## Dropped

Merged into 0516 (owner yes, 2026-12-21).
