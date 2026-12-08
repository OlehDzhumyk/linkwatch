---
id: 0413
title: Pack headline and evening signs leave out a polluted session
status: todo
priority: p2
size: s
depends: 0412
branch:
---

## Why

Review 0412 r2 f1 (should, CONFIRMED by code reading; .git/handover/wave15/0412-opus-r2.md). Owner rule 2026-12-08: a polluted observer can neither confirm nor deny. On base too:
- `headline_report` (crates/lw-support-report/src/lib.rs:138) uses the episodes of all sessions: with 2+ sessions the pack headline can say "line" from a polluted point alone.
- The evening signs (crates/lw-support-report/src/facts.rs:58) read the findings of all sessions: a polluted point can cause or cancel the ISP `EveningCongestion` ask.
Fix: both read through the one polluted rule (`pack_rules::counted_episodes` / `is_polluted`). Kind: behaviour change (pack). Model: Sonnet.

## Done when

- [ ] Rows red on base: clean A ok, polluted B line episodes -> headline does not name the line; polluted B evening findings -> no EveningCongestion ask, and they do not cancel a clean one.
- [ ] One-session pack and all-clean packs unchanged; golden diff none or explained.
- [ ] Owned files: 

## How to check

Full CI; local golden check.

