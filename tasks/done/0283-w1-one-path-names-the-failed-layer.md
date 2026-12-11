---
id: 0283
title: W1: one Wi-Fi path names the failed layer (line, internet, DNS, DHCP) instead of single_path
status: done
priority: p1
size: m
depends:
branch: t3/implement-task-0283
---

> Superseded 2026-12-06 by task 0300 (merged, CI green at 1704908), which uses gateway evidence per episode instead of the tick state. The boxes below describe the rejected design; they stay open on purpose. Do not start this task.

> Blocked 2026-12-06: tried on branch `t3/implement-task-0283` (not merged); two review rounds found false network blame (a tick state does not prove a gateway reply for the whole episode). Replaced by task 0300.

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../../docs/audit/collector-analyzer-2026-12.md), F1
and section 1. Owner rule: a Wi-Fi-only session is a first-class case.

A single path always gets cause `SinglePath`, whatever its state:
`crates/lw-core/src/analyze/stages/cross_path.rs:140-142` (`comparable == 0`) and the live
`crates/lw-core/src/classify.rs:272-273`. The headline (`verdict/single.rs`) then gives a count and
"add a second path"; the advice (`lw-router/src/advice.rs:397`) gives nothing; the alert says
`single_path`.

But one path proves some layers. `IspDown` needs a gateway reply in the same tick, so the radio
and the router worked and the ISP hop did not answer. `WanDown` with a known hop, `DnsDown` and
`NoIp` are also layer facts. Only `LanDown` (radio vs router) needs a second path.

Decision for the owner (record it in an ADR): reuse the layer verdicts (`LineProblem`,
`InternetProblem`, `UpstreamProblem`, `Dns`) for one path, or add a one-path variant. Recommended:
reuse them, with a caveat sentence "one path: the router itself is not excluded", because the
user action is the same. ADR 0009 still applies: an unknown hop gives upstream, not line.

Model: Opus (design choice, every surface). Kind: behaviour change.

## Synthetic reproduction

One path `wlo1` (Wi-Fi). Gateway 192.0.2.1 answers every tick in 4 ms. ISP hop 198.51.100.1 is
known (answered before) and stops for 600 s; 203.0.113.10 also fails. States: `IspDown` for 600
ticks. Today: cause `single_path`, headline `single_health` "… Add a second path to separate
Wi-Fi from the line." Wanted: cause `line_problem` (or the ADR variant), headline names the line.
Negative rows: the same with `LanDown` stays `single_path`; the same with the hop never seen
gives `upstream_problem`.

## Done when

- [x] Dropped by the owner 2026-12-09 (D7); the items below are not done.
- (not done) An ADR records the decision; CONTRACTS and ARCHITECTURE name it.
- (not done) `cross_path::decide` and `classify::verdict` give the layer for one path from the state; `LanDown`, `Degraded` and `LinkDown` stay `SinglePath`. One rule, used by live and analyzer.
- (not done) Table rows for `IspDown`, `WanDown` (hop known and unknown), `DnsDown`, `NoIp`, `LanDown` on one path; the `IspDown` row fails on master.
- (not done) Every surface: headline, Markdown, support pack (EN, natural UK), advice, alert, web UI, locales, ts-rs bindings, `dist`; CHANGELOG.
- (not done) Each golden diff entry is explained (Golden-change trailer).
- (not done) Owned files: crates/lw-core/src/classify.rs, crates/lw-core/src/analyze/stages/cross_path.rs, crates/lw-core/src/verdict/**, crates/lw-router/src/advice.rs, crates/lw-support-report/src/**, crates/lw-run/src/tick/overrun.rs, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, docs/adr/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/done/0283-*.md

## How to check

`TARGET_VOLUME=lw-target-0283 scripts/ci.sh --docker`.

## Outcome

Dropped by the owner 2026-12-09 (questionnaire D7): not done, no work. The analyzer is frozen (no new cause names before 1.0).
