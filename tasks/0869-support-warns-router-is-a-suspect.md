---
id: 0869
title: "The report for the provider says that the router is a suspect too, when the layer is not separated"
status: todo
priority: p2
size: s
depends: 0763
branch:
---

## Why

At `router_or_beyond` the proof does not separate the router from the line behind it ([ADR 0027](../docs/adr/0027-two-paths-need-a-router-answer-to-name-a-layer-beyond-it.md)). The support dialog sends such a pack to the provider with no word about it. The person pays for a visit that finds a broken home router.
Question 22 of HANDOFF.md. The owner delegated it on 2026-12-26; the coordinator decided yes.

## Done when

- [ ] The readiness of the pack has one more warning at `router_or_beyond`: the router is a suspect too, and one step that separates the two (the advice that exists, `next.router_or_beyond`; no second rule).
- [ ] The dialog still selects the recipient: this is a warning, not a stop (SUPPORT-S2 stays true).
- [ ] The CLI, the web dialog and the Markdown pack show it, in English and Ukrainian.
- [ ] A session with several outages: the warning comes only when an outage with this verdict is in the pack.

## How to check

A table test over all verdicts, red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-support-report/src/**`, `docs/ui/support.md`, `CHANGELOG.md`, `tasks/0869-*.md`
