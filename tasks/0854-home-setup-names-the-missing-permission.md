---
id: 0854
title: "The home setup names the missing permission when the platform hides the router MAC"
status: todo
priority: p2
size: s
depends: 0668, 0700
branch:
---

## Why

Finding f5 of `reviews/2026-12-22-0648-claude-opus-5-6-r1.md`, split from 0700 (coordinator, 2026-12-25): a new `HomeBlocker` value changes `testdata/compat/api-fields.txt` and the bindings, which 0668 changes at the same time. It must be closed before the macOS router and Wi-Fi readers give data.

## Done when

- [ ] When the platform hides the router MAC (`HIDDEN_MAC`), the home setup has its own reason. It names the missing permission and does not say "try again".
- [ ] When the MAC is only not known yet, the text of today stays.
- [ ] The reason reaches the API text, the bindings and both UI languages.
- [ ] Review 0700 r1, f1: a row of `only_pairs_that_are_all_the_same_confirm_the_network` has one `Different` and one `Unknown` pair; it is red when `Unknown` ranks below `Different`.
- [ ] f2: a test of `scan_merge` has a known BSSID that changes its place between two scans.
- [ ] f3: with the placeholder as each BSSID, the web UI does not mark each row as the connected one (`src/web/ui/src/format.ts`).
- [ ] Review 0668 r1, f5: the list `passed` in `crates/lw-sense/src/probe/icmp/refusal.rs` has a limit, also in a flood of ICMP errors.
- [ ] f6: an answer with a wrong token in the late wait is counted, or the text of the counter says that it is not.
- [ ] Follow-up of 0853: the UI text `pb.p9.start` (en, uk) says `sudo -u linkwatch linkwatch check --deep`, as `docs/PLAYBOOKS.md` P9; as root the check hides faults of the service user.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-sense/src/probe/icmp/refusal.rs`, `crates/lw-sense/src/probe/late.rs`, `crates/lw-core/src/compare_tests.rs`, `crates/lw-live/src/scan_merge.rs`, `crates/lw-core/src/home_network/**`, `crates/lw-web/src/api/home.rs`, `crates/lw-web/src/home_tests.rs`, `testdata/compat/api-fields.txt`, `src/web/ui/src/**`, `src/web/ui/test/home.mjs`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0854-*.md`
