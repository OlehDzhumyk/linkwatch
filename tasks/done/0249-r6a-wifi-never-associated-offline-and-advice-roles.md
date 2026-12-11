---
id: 0249
title: R6a: a Wi-Fi path that never associated is a never-had-link path offline too; the one-path advice looks at both roles (review 6, must fix)
status: done
priority: p1
size: s
depends:
branch: t3/implement-task-0249
---

## Why

Opus review 6 (63fb442..640fa34), quality item 1 and architecture should-fix on `single.rs`; checked by the coordinator.

1. Must fix. `ingest.rs:176` counts a no-link tick only for wired paths (`is_no_link` is false for Wi-Fi,
   `classify.rs:225`), so a Wi-Fi that never associates gets `ticks > 0`, `never_had_link()` is never
   true for it, and `Unlinked::Wifi` / `single_health_no_wifi` (0209) cannot occur. The live rule
   (`takes_part_in_verdict`, `last_carrier == None`) leaves such a path out; offline it takes part.
   Failing input: eth0 measured with one 30 s WanDown; wlo1 configured, carrier false on every tick.
   Wrong output: wlo1 has 0 % availability and one session-long episode, every eth0 episode merges
   into 1 incident, the verdict is two-path, no `f_never_link`, no `single_health_no_wifi`.
   Fix: offline = live: a Wi-Fi path with no carrier yet in the run takes no part (no-link). Add an
   ingest-level row (from samples, not a hand-built `IfaceReport`).
2. Should fix. The advice ignores the role of the measured path: measured eth0 + unlinked eth1 says
   "connect the cable to separate Wi-Fi from the line"; measured wlo1 + unlinked wlan1 says "connect it
   to the Wi-Fi". Choose the unlinked path whose role differs from the measured one; otherwise
   "add a second path". `verdict/tests.rs:569` builds the eth0/eth1 case: make it assert this.
3. Should fix (wording, quality item 5 and nit 8). The health sentence: say what "all causes" counts
   (EN e.g. "downtime of every cause except the measuring host"); UK uses the one term of
   `vc.inconclusive` ("які не вдалося віднести до причини"); leave out the inconclusive clause when
   the count is 0. EN `locale_en.ts`, UK `locale_uk.ts` and `i18n/headline.rs` (natural Ukrainian).

Model: Opus. Kind: behaviour change (golden diffs explained per entry).

## Done when

- [x] Rows for items 1 and 2 fail on master (output shown); the item 1 row starts from samples.
- [x] Offline and live agree on a never-associated Wi-Fi (one row through both). Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0249 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-model/src/**`, `crates/lw-support-report/src/i18n/**`, `src/web/ui/**`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/done/0249-*.md`.

