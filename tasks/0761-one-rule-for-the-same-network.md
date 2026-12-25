---
id: 0761
title: "'The same network' is proved or not proved, by one rule"
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K1. Without a router MAC, `same_target` (`crates/lw-core/src/target_network.rs`) says `Same` for equal router address and subnet; `compare` says only `Likely` for the same facts.
A Mac gives no router MAC and no Wi-Fi name. Two homes with equal private addresses then look like one network, and one session goes on across both.

## Done when

- [ ] One function in `lw-core` gives `same`, `likely`, `different` or `not known`, with the reason. `same` needs a real MAC. The placeholder MAC is no MAC.
- [ ] The report has the state table first: each caller of today (`session_choice`, `next_start`, `target_watch`, `check`, `compare`), each answer, what the caller does.
- [ ] After a change of the link with no MAC the session goes on and stores "network not proved". It splits only when another fact differs. Test: two homes with equal addresses, no MAC, no Wi-Fi name.
- [ ] An action that sends load or scans the network needs `same`, or a question to the person.
- [ ] Linux with a known MAC: no result changes, no golden file changes.
- [ ] The rules of 0693 and 0700 stay as they are.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures (a session rule changes).

Files you own: `crates/lw-core/src/target_network.rs`, `crates/lw-core/src/compare.rs`, `crates/lw-run/src/{session_choice,next_start,target_watch}.rs`, `docs/design/target-network.md`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0761-*.md`
