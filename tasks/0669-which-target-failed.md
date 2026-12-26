---
id: 0669
title: "Probe answers: which target failed, and what the ISP hop search found"
status: todo
priority: p1
size: m
depends: 0641, 0667
branch:
---

## Why

The session stores "2 of 3 answered", but not which one failed or why. A failed search for the ISP hop leaves only a log line.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows A4, A5, A6 and A8, decision D4.

## Done when

- [ ] `MultiResult.fails` (optional): one entry for each different cause, with the indexes of the targets, the error code and `refused` when it is there. For `net`, `tcp`, `net6` and `tcp6`.
- [ ] `MultiResult.rtts` (optional) as decision D4 says. Owner 2026-12-22: always (D4 a).
- [ ] `MultiResult.refused_tcp` (optional): the indexes of the TCP targets that refused. They stay `ok`.
- [ ] `ok`, `of` and `rtt_ms` do not change. A changed target list starts a new session, as today: a test shows it.
- [ ] Event `isp_hop_search`: `found`, `silent_private`, `silent_public`, `second_nat` (with the two RTT values), `no_answer`. No address. At most 1 per 10 min and only on a change.
- [ ] The day size is measured with and without the new fields, and the report has both numbers.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] (owner 2026-12-26, [docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 7, P2): a missing gateway or ISP hop result has a reason: "not sent" and "no answer" are different, and the target is known.
- [ ] (owner 2026-12-26, [docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 7, P5): the change of the ISP hop is a typed event. The note text stays, so the analyzer and old sessions give the same result.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: `crates/lw-run/src/tick.rs` (it must become smaller), new `crates/lw-run/src/tick/multi.rs`, `crates/lw-run/src/tick/ipv6.rs`, `crates/lw-sense/src/probe/{mod,tcp,tcp6}.rs`, `crates/lw-run/src/background.rs`, new `crates/lw-model/src/model/isp_hop_search.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0669-*.md`
