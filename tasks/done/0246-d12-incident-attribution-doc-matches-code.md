---
id: 0246
title: D12: docs/INCIDENT-ATTRIBUTION.md matches the code (item 9 of 0218, after 0209)
status: done
priority: p2
size: xs
depends: 0209
branch: t3/w14-cleanup
---

## Why

Item 9 of task 0218 (doc audit 2026-12-03), held back because 0209 changed the same file.
docs/INCIDENT-ATTRIBUTION.md: the header is not a design any more; §3 field names of `IncidentFacts`
(`OwnTicks`, the `*_near` fields); `Inconclusive` in §6 and the mapping table; limits in
`attribution/limits.rs`; M8 done; no `can_judge`; M16 in the session-wide list (per outage since
0208, text with the count since 0209); real E2E ids. Check each claim against the code first.

Model: Sonnet. Kind: docs.

## Done when

- [x] Each part fixed or written down as not needed, with the reason. `tools/check-doc-paths.py` and full CI pass.

## How to check

`TARGET_VOLUME=lw-target-0246 scripts/ci.sh --docker`.
Files you own: `docs/INCIDENT-ATTRIBUTION.md`, `tasks/done/0246-*.md`.


## Result

Code paths below are in `crates/lw-core/src/analyze/` unless they say another place.

| Changed part | Code |
|---|---|
| Header: implemented, not a design | `attribution.rs:241`, `stages/facts.rs:31`, `stages/masking.rs:46` |
| §1: the host sends `thermal_throttle` and `undervoltage` (the old text said never) | `crates/lw-sense/src/host.rs:368`; the detective reads samples, `ingest.rs:105` |
| §3: field names of `IncidentFacts`, `OwnTicks`, `*_near` | `attribution/facts.rs:12`, `:57`, `:76`; sources `stages/facts.rs:113` |
| §4: scan seconds with the scan tail; limits file | `attribution/candidates.rs:34-45`, `attribution/limits.rs` |
| §5, §5a: router reboot and WAN down, exact channel change, carrier, `clock_jump` | `attribution/network.rs:28`, `:63-69` |
| §6: `inconclusive`; confidence `high` sources; the caps | `attribution.rs:48`, `attribution/network.rs:69`, `attribution/blinding.rs:10`, `stages/masking.rs:169`, `:179` |
| §6a: where the signal and busy limits live | `attribution/limits.rs:49`, `crates/lw-model/src/limits.rs:42` |
| Mapping: `origin`, `inconclusive`, load incidents are not network incidents | `stages/facts.rs:64`, `stages/incidents.rs:108`, `mod.rs:126`, `:158` |
| §7: real E2E tests | `attribution_tests.rs` (`a10_e2e_…` and others), `tests/host_and_router.rs` |
| §10: M8 done, with its limit | `crates/lw-core/src/classify.rs:39`, `:48`, `crates/lw-core/src/classify/loss_window.rs:79-86` |
| §10: no `can_judge`, no `wifi` element; `beyond_router_proven` | `attribution.rs:123` (`Element`), `attribution/blinding.rs:32` |
| §10: M16 in the lists and the table; its rule since 0250; not after the M10 cap | `stages/masking.rs:64-87`, `engine.rs` (the count comes before the cap) |
| §10: power-save is `polluted` only from 5 % | `stages/observer.rs:160` |

`tools/check-doc-paths.py` no longer exists (task 0327); `ak docpaths` passes.

## Follow-ups

- Review r1 f1 (nit): §3 `comparable_paths` "had link for the whole episode" overstates `stages/cross_path.rs:89-96`. f4 (nit): §7 test path is relative to `crates/lw-core/src/analyze/`.
