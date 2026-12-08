---
id: 0383
title: "A session where no path ever had link does not get the all_ok_clean headline"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Found by the 0278 worker (2026-12-08) while it built `verify-linkwatch`. Input: a session where
no interface has link for the whole run (`wlan0` and `eth0` both `link_down`). The live verdict is
`unknown`, but the report headline is "All monitored paths are healthy with no drops recorded."
(`all_ok_clean`). Cause: `single()` returns `None` and the headline falls through to the last
branch of `crates/lw-core/src/verdict/mod.rs` (about :340). The headline must never say healthy
when nothing was measured. Release blocker (live and report disagree).

## Done when

- [ ] Red first: a row (lowest layer, verdict headline tests) with every path `link_down` all run
      fails on base: it gets `all_ok_clean`.
- [ ] The headline says no path had link (a new or existing code; EN and UK text; `Msg`), and
      live, report, Markdown and support pack agree (AGENTS.md "Hit every surface").
- [ ] `verify-linkwatch` gets an expected row for this case, or the skill says why not.
- [ ] Golden: no change, or each entry explained (behaviour change, ADR 0003).

## How to check

`ak check fast`; full CI; local golden check; `verify-linkwatch`.

## Follow-ups
