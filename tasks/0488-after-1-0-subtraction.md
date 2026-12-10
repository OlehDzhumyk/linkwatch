---
id: 0488
title: "After 1.0: release arch review 16 subtraction and seams"
status: todo
priority: p2
size: m
depends: 0133
branch:
---

## Why

Release architecture review 16 (2026-12-10): maintenance cost, no data risk. Full text:
the review output kept by the coordinator. Kind: refactor (no golden file changes). Model: Sonnet.

## Done when

- [ ] One atomic file write helper (`tempfile::NamedTempFile::new_in` + `persist`, mode, owner, dir fsync) replaces the 7 writers (credentials.rs:294, guests.rs:221, lw-store lib.rs:472, level_task.rs:232, mark_intake.rs:173, cli/level.rs:204,232).
- [ ] One `read_private(path, max_bytes, forbidden_mode_bits)` in lw-config replaces credentials.rs:130, guests.rs:167-207, level_task.rs:221.
- [ ] `pairing_routes.rs:211-216` `guest_secret` and `pairing.rs:15` `WAIT_ALPHABET` use `credentials::generate` and a public `ALPHABET`.
- [ ] One readiness level enum (`lw_model::StartReadiness`) replaces `ReadyLevel` / `web::CheckLevel` and `Level` / `web::LineLevel` chains (`src/cli/start_check.rs:180-215`).
- [ ] `src/web/ui/test/playbooks.test.mjs` deleted (`views.mjs:21` runs `runPlaybookTests`).
- [ ] lw-check takes a `Net` trait object; the `#[cfg(test)]` branches in `net.rs:12-63`, `preflight_net.rs:171,197-214` and `fake_arp` go.
- [ ] `credentials.rs:188` `trust_test_dir` and `test_owner` behind `#[cfg(any(test, feature = "test-util"))]`.
- [ ] `daily_task.rs:129,145,166` and `digest_task.rs:86` global `OnceLock` hooks become required `RunOpts` fields.
- [ ] UI rules: one server `connected` flag per path replaces `problem.ts:28-31` and `first_run.ts:155-157`; the playbook table and `nextStep` (`playbooks.ts:31-60`) move to Rust or an ADR says why the UI holds them; `playbooks.ts:9` uses the generated `EvidenceLevel`.

- [ ] 0489 follow-up: `lw-router` advice text `advice.verdict_dns.rec` says "the provider's DNS"; align with the neutral "assigned DNS servers (from DHCP)" of 0489 (frozen extension: owner yes first).

## How to check

`ak check fast`; full CI; no golden file changes.
