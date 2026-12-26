---
id: 0488
title: "After 1.0: release arch review 16 subtraction and seams"
status: todo
priority: p3
size: m
depends: 0133, 0537, 0598, 0599
branch:
---

## Why

(0595: every box below is still open on b841f044, except where it says so. This task goes last: it touches the files of the other groups.)

Release architecture review 16 (2026-12-10): maintenance cost, no data risk. Full text:
the review output kept by the coordinator. Kind: refactor (no golden file changes). Model: Sonnet.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): done are the base `Sample` helper (`test_util.rs`) and the test of the `public_addr` hash (`guest_view/events.rs`). `guest_secret` is gone. The `views.mjs` lines are now 28 and 643. The rest is open.

## Done when

- [ ] (A runtime `tempfile` dependency needs an owner yes; a helper with `std` does not.) One atomic file write helper (`tempfile::NamedTempFile::new_in` + `persist`, mode, owner, dir fsync) replaces the 7 writers (credentials.rs:294, guests.rs:221, lw-store lib.rs:472, level_task.rs:232, mark_intake.rs:173, cli/level.rs:204,232).
- [ ] One `read_private(path, max_bytes, forbidden_mode_bits)` in lw-config replaces credentials.rs:130, guests.rs:167-207, level_task.rs:221.
- [ ] `pairing_routes.rs:211-216` `guest_secret` and `pairing.rs:15` `WAIT_ALPHABET` use `credentials::generate` and a public `ALPHABET`.
- [ ] One readiness level enum (`lw_model::StartReadiness`) replaces `ReadyLevel` / `web::CheckLevel` and `Level` / `web::LineLevel` chains (`src/cli/start_check.rs:180-215`).
- [ ] (`views.mjs:27,566` runs the checks.) `src/web/ui/test/playbooks.test.mjs` deleted (`views.mjs:21` runs `runPlaybookTests`).
- [ ] lw-check takes a `Net` trait object; the `#[cfg(test)]` branches in `net.rs:12-63`, `preflight_net.rs:171,197-214` and `fake_arp` go.
- [ ] (0595: behind debug assertions since task 0512, `credentials.rs:159-195`; still not cfg-gated.) `credentials.rs:188` `trust_test_dir` and `test_owner` behind `#[cfg(any(test, feature = "test-util"))]`.
- [ ] `daily_task.rs:129,145,166` and `digest_task.rs:86` global `OnceLock` hooks become required `RunOpts` fields.
- [ ] UI rules: one server `connected` flag per path replaces `problem.ts:28-31` and `first_run.ts:155-157`; the playbook table and `nextStep` (`playbooks.ts:31-60`) move to Rust or an ADR says why the UI holds them; `playbooks.ts:9` uses the generated `EvidenceLevel`.

- Owner item, moved to 0516: 0489 follow-up: `lw-router` advice text `advice.verdict_dns.rec` says "the provider's DNS"; align with the neutral "assigned DNS servers (from DHCP)" of 0489 (frozen extension: owner yes first).

Moved here by the triage 0595
- [ ] `analyze/markdown.rs` lives in a surface, not in `lw-core` (0128). No golden file changes.
- [ ] `Sample::new`: a new field of `Sample` does not change 40 files (each writes `pkt_delta:` by hand) (arch review B f6).
- [ ] One minute fold: `crates/lw-live/src/agg.rs:58` and `crates/lw-web/src/api/live_history.rs` (`fold_samples`) count the same minutes with two rules (arch review C f7).
- [ ] `next_speed_test` (`crates/lw-live/src/agg.rs:112`) moves to `lw-run`, so `lw-live` needs no `lw-config`; the number 500 in `crates/lw-run/src/background.rs:278` is a named limit (arch review B f8).
- [ ] The subtraction list of 0537: `until_stop` next to `sleep_or_stop`; `Ctx::session_dir()`; `PathState::is_good`; `LinkState::is_up`; one `read_u64` (`link/sys.rs:110`, `lw-check` `host.rs:20`); `ScanTracker::state`, `lw-sense/src/tunnel.rs` (if no user stays) and the `set_mut` test shim go; `ManagerEvent::gap`.
- [ ] Guest view (0551): `Call::Page` rows of `crates/lw-web/src/api/tests/guest_routes.rs:469-488` assert the status code; `alias_names` (`crates/lw-model/src/iface_alias.rs:82-90`) rebuilds an object only when a key changes; `rekey` (`guest_view.rs:317`) moves next to it; the alias step of `evidence_for` (`guest_view.rs:385`) and the re-export (:327) go if a test shows the same result; a redact test row for a non-`iface` string and a key clash.
- [ ] Guest view test: the `public_addr` event has no `hash` (0536 f2; the code clears it, `guest_view.rs:186`).
- [ ] Test log capture (0554): the helper moves out of `crates/lw-run/src` (for example `crates/test-support/log_capture.rs`); no `#[path]` across layers; `src/cli/test_log.rs` keeps only its subscriber.
- [ ] `STAMP_FORMAT` in `crates/lw-store/src/session_id.rs`, used by `evidence/report.rs:75` and `index.rs:52` (0554).
- [ ] `journal_note` (`crates/lw-run/src/session_choice.rs:145-164`) takes typed fields, not the text of `network_note` (0554).
- [ ] The doc of the repeat test (`crates/lw-run/src/log/tests.rs:172`) claims a 86400 s case that the test does not count: correct it (0554).

## How to check

`ak check fast`; the checks of AGENTS.md "Verifying"; no golden file changes.
