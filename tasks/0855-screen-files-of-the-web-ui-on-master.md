---
id: 0855
title: "The screen files of the web UI are on master and `ak ui check` reads them"
status: done
priority: p2
size: s
depends:
branch: t3/task-0855
---

## Why

Owner, 2026-12-25: yes to the merge of `docs/ui/` (branch `trial/ak-ui-docs`) and to the change of `.agent-kit.toml`. The UI work comes much later, so this is preparation only: no change of the UI.
A trial on master passed with three config lines: 198 scenarios, 101 with a test, 25 by hand, 30 not built, 42 with no proof.

## Done when

- [x] `docs/ui/` is on master. Each row that the UI changes since `ccd1d162` touch is compared with the code and is true. (On master with the merge of this branch.)
- [x] `.agent-kit.toml` has `ui.dir`, `ui.platforms.web.tests` and `ui.platforms.web.test_name` (values: the trial report of the coordinator). No other key changes.
- [x] `ak ui check` stops with 0. The report lists the rows with no proof; it writes no new UI test.
- [x] `AGENTS.md` or `docs/process/coordinator.md` says in one line when a brief uses `ak ui for`.
- [x] Not in this task: `ak ui go`, `ak ui for --tests`, a CI gate, a repair of the UI (0767).

## How to check

`ak ui check`, `ak check fast`, `ak privacy`.

Files you own: `docs/ui/**`, `.agent-kit.toml`, `AGENTS.md`, `docs/process/coordinator.md`, `tasks/0855-*.md`

## Follow-ups

Found while the rows were compared; read in the code, not seen in a browser. Nothing is repaired here.

- The event list shows only the code for seven kinds that the service writes: `manager`, `public_addr`, `reader_state`, `radio_notice`, `router_facts`, `late_reply`, `reply_ttl` (`describe` in `src/web/ui/src/format.ts`, the default case). The tone is "info", so the filter "important" shows them too. `CASES` of `src/web/ui/test/event_kinds.mjs` has none of them. Fits 0767 or the UI pass (row SESSIONS-S16).
- With the verdict `router_or_beyond`, the support dialog opens for the provider with no warning that the router is a suspect: `redirect` in `crates/lw-core/src/pack_rules/readiness.rs` has no case for a router fault (`router_problem` is the same). Decide if this is wanted (row SUPPORT-S2).
- The new rows SESSIONS-S25, SESSIONS-N6 and MAP-N2 have a server test only, no UI test.
- Review f1 (NOW-S28, the condition is too broad) and the seven event kinds are now boxes of 0767. Review f2, f3: the line in `coordinator.md` can name "2-4 rows that the change can break" and only the files of `covers.web`.
