---
id: 0226a
title: Spec for 0226: ICMP path trace and Path MTU, collection only
status: done
priority: p2
size: s
depends:
branch: t3/w75-specs
---

## Why

Task 0226 changes the session format (two new events) and the evidence bundle (ADR 0018 D5).
Coordinator rule 1: such a change needs a spec first. Owner answer 2026-12-09: "collect only".
Spec: [docs/design/path-trace.md](../../docs/design/path-trace.md).

## Done when

- [x] Trigger, limits (hops, probes, timeouts, rate, one trace per incident per path), level `deep`.
- [x] `path_trace` and `pmtu` event format, additive by the `v` rules of docs/CONTRACTS.md.
- [x] Redaction of hop addresses (session and bundle, as ADR 0018 D5).
- [x] Files that 0226 owns and Rejects for its worker.
- [x] Decisions listed (coordinator, under the owner's 2026-12-10 overnight mandate; owner may revert).

## How to check

Read the spec. `ak check fast` (doc gates) and `ak privacy` pass.
