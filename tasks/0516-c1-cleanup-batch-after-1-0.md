---
id: 0516
title: One batch of review nits: keep only items with a user effect
status: blocked
priority: p2
size: m
depends:
branch:
---

## Why

Small items that reviews and closed tasks left open. Source: `HANDOFF.md` section 2 (lines
"Follow-ups for the cleanup batch" and "From the cleanup wave") and the boxes that W0 moved out of
closed tasks (plan-after-1.0 section 3, 2026-12-13).

This file has 39 work boxes, over 15. Before a brief, split it in C1a and C1b: C1a = the Rust boxes (lw-core,
lw-store, lw-session, lw-run, lw-support-report, lw-web), C1b = docs, UI words, process files.
Each box names its source. Each brief names the files of its boxes; the owned-files line is the upper bound. Boxes are grouped by crate, then docs, UI, process.

The arch review items B f4, B f5 and C f9 ("cheap ones may join") are not here. The coordinator
decides.

A rule for every box: a behaviour change starts with a test that fails on master. A change of a
golden file needs an explanation per entry and the `Golden-change` trailer.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): only the golden refresh and the owner items are open. There is no C1a/C1b split now. The step of `scripts/ci.sh:175` is another one now. The Ukrainian default text is at `locale_uk.ts:722`.

## Done when

lw-core
- [x] 0373 f4: the pack status at -67 dBm (`DEGRADED_SIGNAL_DBM`, `crates/lw-support-report/src/points.rs`) prints a value that reads as degraded (for example -67.4). Use `verdict::printed_dbm` with the limit as an argument (`crates/lw-core/src/verdict/dbm.rs`), not a second rounding rule. It needs one export line in `crates/lw-core/src/verdict/mod.rs`. A row for it fails on master. Source: task 0373.
      Evidence (0516a1): `printed_dbm_for` + `printed_point_dbm` in crates/lw-core/src/verdict/dbm.rs; test `a_point_row_prints_a_signal_that_reads_as_its_status` (crates/lw-support-report/src/tests/point_signal.rs), red on dca365bd: `(Degraded, -67 dBm)`.
- [x] 0505 r1 (reviews/2026-12-10-0505-claude-opus-5-5.md): `measured()` is also written in `compare/rows.rs`, `compare/one_path.rs` and `pack_rules/wifi_only.rs`: one function.
      Evidence (0516a1): `ticks > 0` is gone from compare/rows.rs, compare/one_path.rs, pack_rules/wifi_only.rs and lw-support-report facts.rs; all use `IfaceReport::measured()` (pure refactor, no red test).
- Split: the field moved to 0599, the web part to 0537: 0403 r1 (reviews/2026-12-10-0403-claude-opus-5-5-r1.md): f2 the report `coverage_limits` field; and the `cp_not_ranked` string (`crates/lw-support-report/src/points.rs`, `locale_en.ts`, `locale_uk.ts`).
      Part 0516a1 (box stays open): `cp_not_ranked` has one Rust text, `SessionRow::not_ranked_mark()` (crates/lw-core/src/compare.rs), used by the comparison Markdown and the pack (pure refactor). NOT DONE: the `coverage_limits` report field (needs `analyze/export.rs`, `report.ts`) and the web use of `m.cp_not_ranked` instead of `cmp.not_ranked` (needs `sessions.ts`): files outside the brief of 0516a1.
- [x] 0503 r1 (reviews/2026-12-10-0503-claude-opus-5-5.md): f1 `is_recovery` (`crates/lw-core/src/classify/debounce.rs`) also counts good with good from a mid-run Unknown (the ok/degraded line stays unknown). f2 the hold is up to 2 x `tcp_s`: cap it or document it. f3 a live wiring test with non-default `Intervals`. a2: f3 done, commit a64d5aa9 (`the_live_paths_take_the_unknown_hold_from_the_tcp_period` goes through `Paths::new`); f1, f2 are not a2. Box closed: f1, f2 by 0516a1, f3 by 0516a2 (review 0516 r2 f1).
      Part 0516a1 (box stays open for f3): f1 done on base (crates/lw-core/src/classify/debounce.rs:109 `!good(self.current)`; rows `o u10 o d o`, `o u10 d o d`; two rows added for degraded, unknown, good); f2 done on base (crates/lw-core/src/classify/limits.rs:98-103 states the bound 2 x `tcp_s`). f3 is 0516a2.

lw-model
- Moved to 0599: 0498 r1 f2 (reviews/2026-12-10-0498-claude-opus-5-5.md): the repeater words are English only in `ev.detail`. They need the typed security note (arch review C f8). Done after 1.0: now.
- [x] 0483 r1 f1 and f5b (task 0483): the `path_trace` event gets the `error` code (`PathTrace`, `crates/lw-model/src/model/trace.rs:100`), as `Pmtu` has. The bundle copy of the `pmtu` event keeps `error` (`crates/lw-store/src/evidence/redact.rs`, the `Pmtu` arm). Spec `docs/design/path-trace.md` section 5.2 gets the `error` row. A new field does not compile until `crates/lw-store/src/compat_tests.rs`, `crates/lw-store/src/evidence/redact_tests.rs` and `crates/lw-web/src/guest_trace_tests.rs` set it. a2: commit 524524ac; RED `the_error_code_of_a_probe_stays_in_the_bundle_copy` and `a_failed_trace_event_names_the_reason` on dca365bd.

lw-store
- [x] 0497 r3 f1 (reviews/2026-12-10-0497-claude-opus-5-5-r3.md): state the `CLOSE_COMPRESS_WAIT` stop budget in the doc comment of `crates/lw-store/src/limits.rs` (line 8 at review time). a2: done on base, `crates/lw-store/src/limits.rs:8-13`.
- [x] 0497 r3 f2 (same file): a test for the `claim_for_append` timeout path (`DroppedRecords`). a2: done on base, test `fs_d07_a_gzip_longer_than_the_wait_counts_each_lost_record_once` (`tests/fs_d07_clock_step.rs:337`).
- [x] 0497 r1 (reviews/2026-12-10-0497-claude-opus-5-5.md): f2 a left day file stays plain after a forward step of 2 days or more; f3 one extra heartbeat after a stall; f4 a step of 1 day goes to the file of D+1. Worker notes: a `FAILURE-SCENARIOS.md` D-row for `fs_d07` (clock step); `crates/lw-store/src/retention/protect.rs`: a future `.gz` is never deleted by age (bounded, does not fill the disk): say so in a doc line; a negative `gap_s`. a2: commit 5b7de041; RED `fs_d07_a_day_file_left_by_a_step_that_stays_is_compressed_later` and `fs_e02_a_stall_of_the_loop_gives_one_heartbeat_and_one_feed_not_two`; f4 pinned by `fs_d07_a_step_of_one_day_forward_goes_to_the_next_day_file_and_loses_no_line` (passes on base, documented limit). Negative `gap_s`: done on base, `crates/lw-store/src/lib.rs:283` (`.max(0.0)`), row "restart with a clock behind the last line" (`tests.rs:385`).
- [x] 0483 r1 f2 (nit): the budget row of `crates/lw-store/src/retention/bundles_tests.rs` (line 211 at review time) can fail on `u2` (`budget(60)` and an `over` value). Make it fail when the rule is wrong. a2: commit c54701c7; the budget row fails under a mutated budget rule.
- [x] 0483 r1 f3 (nit): an index that does not read: `docs/CONTRACTS.md` says that its bundle files count as `other_bytes`, or the code counts them as bundles. a2: commit c54701c7; `docs/CONTRACTS.md` and test `the_bundle_files_of_a_session_with_a_broken_index_count_as_other_bytes`.

lw-session
- [x] b11 r3 (reviews/2026-12-10-b11-0484-0487-claude-opus-5-5-r3.md): "while the clock is new" is still in `crates/lw-session/src/kept.rs` (`Msg` `f_retention_age_waits_slow`). Its locale key (`locale_en.ts`, `locale_uk.ts`) and `lw-check` say "newly synced" everywhere.
      Evidence (0516a1): done on base: `Msg` text "while the clock is newly synced" (crates/lw-session/src/kept.rs:196) equals `m.f_retention_age_waits_slow` in locale_en.ts:1140 and `lw-check`.
- [x] b11 r3: `crates/lw-session/src/kept.rs` (lines 66-70 at review time) counts bundles by `RetentionDeletion.bundle`, not by the `bundle_*` rule names.
      Evidence (0516a1): done on base: `is_bundle` (crates/lw-session/src/kept.rs:159) reads `RetentionDeletion.bundle` first and keeps the `bundle_*` names only for events of dev builds before the mark; rows in crates/lw-session/src/kept_tests.rs:54-65.
- [x] 0372 (mutant check): the row "r3 f3: router loss on heavy bursts" (`crates/lw-session/src/tests/own_traffic.rs:140`) fails when `window_loss = net loss only`. By count, the mutant drops only the merge gap (ticks 101..106), so 23 Degraded ticks per burst stay and `degraded_ticks == 0` fails. Run the mutant and show the red output. Do not commit the mutant.
      Evidence (0516a1): mutant A (`Self::lost` ignores the router: `o.net_fail || (false && ..)`): row "r3 f3: router loss on heavy bursts" red, left `true`, right `false`, 69 degraded ticks. Mutant B (`gw_lost = 0`, the window counts net loss only): row r3 f3 stays green (no router loss reaches the window, so 0 Degraded ticks); the row "control: the same router loss on idle ticks" is red (left `false`, right `true`). Neither mutant is committed.

lw-run
- [x] 0502 r1 (reviews/2026-12-10-0502-claude-opus-5-5.md): f1 a live run past the 60 s bound starts 60 s late (keep `since` at the run start, or write a known limit). f2 the live `host_fault` ignores other failing paths (known limit D18, or pass "another path bad" into `RunFacts`). a2: done on base. f1 `keeps_start` (`crates/lw-run/src/tick/open_run.rs:185`), row "an outage of 1800 s after a reset"; f2 known limit D18 (`docs/ANALYSIS-MAP.md:310`).
- [x] 0500 r1 (reviews/2026-12-10-0500-claude-opus-5-5.md): f2 the hop-memory test needs an ICMP fake (the CI host has no ping permission). f3 keep the reason of an unmeasured IPv4 tick (a count field or one host event). a2: commit 7fad9e75. f2 `Echo4` seam, RED `a_restarted_tick_loop_keeps_the_hop_memory_of_the_run` when the restart drops the hop memory (CI host, no ping). f3 known limit D19 (`docs/ANALYSIS-MAP.md`): it needs a `Sample` field in `lw-model/src/model.rs` or a host alert kind.
- [x] 0498 r2 (reviews/2026-12-10-0498-claude-opus-5-5-r2.md): f1 the Unknown arm of `crates/lw-run/src/target_watch.rs` (line 106 at review time) also needs the subnet compare (a gateway-less LAN to another gateway-less LAN gives a false high alert). f2 a Wi-Fi target with no SSID never checks a rogue DHCP gateway. a2: done on base, `on_lan` (`crates/lw-run/src/target_watch.rs:100-112`, commit 2ed8ab79), gate rows `target_watch/tests.rs` "no gateway on both sides, another subnet (r2 f1)" and "Wi-Fi with no SSID" (r2 f2).
- [x] 0505 r1 (reviews/2026-12-10-0505-claude-opus-5-5.md): f1 a stall after a reset keeps the live run start (check this against the report). f2 a 5 s start row. f3 a `Paths::new` wiring test. f4 a comment in `crates/lw-run/src/tick/stall_oracle`. a2: commits 53e21b9c (f1, f2: rows; they pass on base, so they pin the start), a64d5aa9 (f3), 0567ff38 (f4).
- [x] 0483 r1 f4 (nit): a doc line on `TRACE_DROPPED` (`crates/lw-run/src/trace_task.rs:17`): drops of the last 10 s go into the next session. a2: commit ed97b863.

lw-support-report
- [x] 0169 item 1 (second half): the count `line_n` and the time list of the ask text say the same thing (the list stops at 5 rows: "only the 8 outage(s)" must not show 5 times). `crates/lw-support-report/src/i18n/ask.rs`, `incident_rows.rs`. The Ukrainian plural is done (`uk_plural`).
      Evidence (0516a1): test `the_access_line_ask_says_how_many_of_the_line_times_it_lists` (crates/lw-support-report/src/tests/ask_words.rs), red on dca365bd; text `ask_times_cut` (i18n/ask.rs).
- [x] 0263 items 1, 5, 7 (Rust; task 0263 and the 0217 review): 1 router resets do not replace `all_ok_observer` and `all_ok_load`; 5 readiness and asks say "DHCP server" for a gateway-only change; 7 one test assertion compares `headline_text` with itself, and the three new UK texts have no drift test. Re-check each against the code first: 0504 changed the pack headlines. Fix with a test, or write why it stays. Items 3, 4 and 8 are gone.
      Evidence (0516a1): item 1 test `router_resets_replace_every_healthy_sentence_but_no_layer` (crates/lw-core/src/verdict/tests.rs), red on dca365bd (`all_ok_observer`); item 5 done on base (crates/lw-support-report/src/facts.rs:142; row `a gateway change` in tests/headline.rs); item 7: the table in tests/headline.rs compares with UK literals, and `a_plain_headline_code_has_the_same_ukrainian_text_in_the_pack_and_on_the_page` (i18n/catalog_tests.rs) is the drift test. Follow-up: `live_host_stalled` words differ between the Rust text and the page (the pack never shows it).

lw-web and UI
- [x] 0494 r1 f1 (reviews/2026-12-10-0494-claude-opus-5-5.md): a test that the sign-in paths answer the same for the owner, a guest and a stale cookie.
      Evidence (0516a1): done on base: `the_sign_in_paths_answer_the_same_for_owner_guest_and_stale_cookies` (crates/lw-web/src/guest_tests.rs:371).
- [x] 0501 r1 f1 (reviews/2026-12-10-0501-claude-opus-5-5.md): the per-IP share counts an IPv6 address by its /64.
      Evidence (0516a1): done on base: `share_key` counts an IPv6 peer by `PEER_V6_PREFIX` (crates/lw-web/src/serve.rs:77, limits.rs:95); test `an_ipv6_peer_counts_by_its_64` (serve.rs).
- [x] b11 r3 f2: `src/web/ui/src/events.ts` (line 70 at review time) also counts `bundle_age` and `bundle_share` rows without the `bundle` field as bundles (events of lab dev builds).
      Evidence (0595): `src/web/ui/src/events.ts:79` counts `d.bundle`, `bundle_age` and `bundle_share`.
- Moved to 0537 (still open: `format.ts:328`): 0506 r1 f3 (reviews/2026-12-10-0506-claude-opus-5-5.md): the UI hides `gap_s` 0.
- Moved to 0537 (both still open: `live.ts:205-216`, `cards.ts:22`): 0263 items 2 and 6 (UI): 2 a live security event does not reload the report headline; 6 the header pill says "All OK" above an amber evidence hero. Re-check first: `src/web/ui/src/now.ts` changed since. Fix with a UI test, or write why it stays.
- [x] 0261 Follow-ups: the site plan (`crates/lw-web/src/api/site.rs`, `/api/plan`) reads session summaries for the availability. Give it the report number through `index::report_numbers` too. Check first that it is still true.
      Evidence (0516a1): `build_plan` takes `report_numbers` (crates/lw-web/src/api/site.rs); test `the_plan_reads_the_availability_of_the_report_before_the_summary` (crates/lw-web/src/api/tests/site.rs). Follow-up: crates/lw-web/src/api/sessions.rs:98 has the same lookup line (not in the brief).

Docs
- [x] 0494 r1 f2 and f3: `docs/design/web-token.md` (line 158 at review time) wording; `docs/INSTALL.md` (line 350) and `docs/LIMITS.md`: the cookie rule and the unbounded many-address peer.
      Evidence (0595): `docs/design/web-token.md:157-161`, `docs/INSTALL.md:427-437`, `docs/LIMITS.md:29`.
- [x] 0499 LIMITS rows (report-0499.md, section "## LIMITS", in the coordinator handover folder): `MAX_CONNECTIONS` 64, `HEADER_READ_TIMEOUT` 10 s, `LimitNOFILE` 4096.
      Evidence (0595): `docs/LIMITS.md:28`.
- [x] 0501 LIMITS row (report-0501.md, section "## LIMITS line"): per-address share 32 of 64, body timeout 10 s, no response write timeout. And the `docs/INSTALL.md` /64 share sentence.
      Evidence (0595): `docs/LIMITS.md:28`, `docs/INSTALL.md:438-441`.
- [x] 0496 (reviews/2026-12-10-0496-claude-opus-5-5.md): `docs/INCIDENT-ATTRIBUTION.md` rows for suspend and overlap, the threshold table, and the `a_suspend` locale text.
      Evidence (0595): `docs/INCIDENT-ATTRIBUTION.md:71,206,208,302-304`; `m.a_suspend` in `locale_en.ts:1087` and `locale_uk.ts:1086`. The Markdown text differs: filed as 0599.
- [x] 0502 r1 f3, f4, f5: `docs/INCIDENT-ATTRIBUTION.md` row "at most 60 s" (line 72 at review time) and a `DRIVER_RESET_RECOVER_MAX_S` row in the threshold table; the 5 s tick rows 60 s and 65 s; a blank line before "Count" in `docs/ANALYSIS-MAP.md`. Also the synthetic-three-paths line incident row.
      Evidence (0595): `docs/INCIDENT-ATTRIBUTION.md:72,207`; `crates/lw-run/src/tick/open_run/tests.rs:292,449,450`; `docs/ANALYSIS-MAP.md:323`; golden fixture `synthetic-host-rules` has the line incident row.
- f2 done (`crates/lw-run/src/target_watch.rs:93-99`); f1 (link-local share) moved to 0274: 0506 r1 f1 and f2: a doc line for the link-local (fe80) share; a doc line for a Wi-Fi target with no SSID.
- Moved to 0274: 0185 item 2: `docs/adr/0007-cargo-workspace-enforces-layers.md` (the W4 bullet): the sentence "`compare` takes `SessionResult` values" belongs to the W3 bullet, not to W4.

Golden files
- [ ] Owner, 2026-12-22: refresh allowed when each diff entry is in the known list. The golden snapshots `local-k-a` and `local-k-b` are stale on master (coverage keys). Refresh them. Each entry of the diff needs an explanation and the `Golden-change` trailer. Local fixtures never reach the CI host: run `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`. Source: HANDOFF.md "refresh after rc.1". The owner may want to see the diff.

Process and scripts
- Moved to 0274: 0366: the header of `scripts/verify-changed.sh` states one checkout per target volume: its cleanup removes `wt/*` folders that the worktree list of this checkout does not show (arch review 9 f5, 2026-12-07).
- Moved to 0274: 0290: `effort: high` in `.claude/agents/architecture-reviewer.md` and `.claude/agents/quality-reviewer.md` (the two Opus reviewers); `effort: medium` in `.claude/agents/golden-diff-explainer.md`.
- Moved to 0274: 0183: `.claude/hooks/format-rs.sh` reads the edition with a python walk over `Cargo.toml`. Try one line `edition = "2024"` in `rustfmt.toml` instead (rustfmt reads it). `cargo fmt --check` stays green; the format-hook rows of `.claude/hooks/guard.test.sh` stay green (change only the row for the Cargo walk). Note: `guard.test.sh` now tests only `format-rs.sh`; consider a name that says so.
- [x] 0302 and 0292: ask the ak orchestrator to confirm three `ak merge` gates (an empty branch, a deleted root test file, a raised baseline), and these cases. `ak merge --finish` runs `scripts/ci.sh --host-checks` before the container (`merge.ci_remote_command` in the owner's agent-kit project file); a 501-line file fails it (review 0327 r1 f1). `ak merge --finish` keeps the worktree of a branch whose tip equals a merged tip under another name (a reviewer branch) and of a merged-then-reverted branch (0289 Follow-ups). A disabled test module is caught (0292). A gap goes into `.git/ak-feedback.md`, one line each.
      Evidence (0595): the gates are in `docs/process/coordinator.md` rule 4 (empty branch, removed test, raised baseline); the cases were sent to the ak project (`.git/ak-feedback.md`). `merge.sh` is gone.
- Scope: Owned files: crates/lw-core/**, crates/lw-model/**, crates/lw-store/**, crates/lw-session/**, crates/lw-run/**, crates/lw-support-report/**, crates/lw-web/**, src/web/ui/**, docs/**, scripts/verify-changed.sh, .claude/agents/**, .claude/hooks/**, testdata/golden/**, CHANGELOG.md, tasks/0516-*.md

- [x] First step: read the open items of this task and of 0403, 0437, 0482, 0533, 0535. Keep an item only when it names a user effect; list the dropped ones.
      Evidence (0595): task 0595 has the outcome of each item of 0403, 0437, 0482, 0533 and 0535.

## Owner decisions (moved here by the triage 0595, 2026-12-22)

This task now holds only decisions. Each line waits for the owner. No code without a yes.

- Not selected (Owner, 2026-12-22), stays a known limit: D19, the reason of an unmeasured IPv4 tick: a new `Sample` field or a host alert kind (0500 r1 f3; stored format).
- Moved to 0858: Owner, 2026-12-22: yes, add the flag. `linkwatch analyze` has no `--lang` flag, so the Markdown is English only (0482, from 0428 r1 f3; new CLI flag).
- Not selected (Owner, 2026-12-22), the field stays: delete `CompareReport.blinds` (`crates/lw-core/src/compare.rs:194`, JSON only) (0403; output format).
- [ ] owner: a clear step name at `scripts/ci.sh:175` (0403, 0312 nits; CI file).
- [ ] owner: labelled nights and the masking count (`docs/RELEASE-1.0.md:112`, arch review A f5): the owner writes the labels.
- [ ] owner: a lower priority for the heavy thread (`crates/lw-run/src/heavy_queue.rs:12-15`, arch review B f7): needs a dependency. Decide after the numbers of task 0601.
- [ ] owner: the router advisor (frozen extension): it takes the largest RTT of all paths, also Wi-Fi, for bufferbloat (`crates/lw-router/src/advice.rs:277-279`, arch review C f5a); its fallback texts are English (C f6); `advice.verdict_dns.rec` says "the provider's DNS" (0488).
- [ ] owner: the UPnP source of the public address and `f_double_nat` (0225; `lw-router` is a frozen extension).
- [ ] owner: `scan_external` ticks per day on lab: a run that needs an owner yes. If many, an external scan is a weak suspect (0537).
- [ ] Owner, 2026-12-22: yes, "обмеження частоти" and "типово". Natural Ukrainian words for `троттлінг` (7 keys) and `за замовчуванням` (`locale_uk.ts:709-710`) (0538 f6).

Owner boxes also stay in tasks 0127, 0152, 0264, 0530 and 0534.

## How to check

Per box: the test that failed on master now passes. Docs boxes: the quoted file shows the line.
The checks of AGENTS.md "Verifying". A golden diff: `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`, and
the `golden-diff-explainer` agent before the merge. CHANGELOG `Unreleased` has one line per user-visible change.
