---
id: 0437
title: Wave A follow-ups: ntfy plain body, observer stop on a closed channel, UI text for rtnl and dhcp_lease events, UK stall sentence
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Follow-ups from wave A (2026-12-08): reviews/2026-12-08-0420-claude-opus-5-5-r1.md f3, worker notes of 0420, 0421, 0425. Kind: behaviour change (alert delivery, UI words). Model: Sonnet. Each item is small; split if one grows.

1. (0420 r1 f3, existing) ntfy shows the raw JSON as the message (crates/lw-notify/src/on.rs:71-93), so the readable alert never reaches a phone. Want: a plain-text body and the `Title` header for ntfy; UTF-8 titles stay correct.
2. (0421 worker) Observer loops wait only for `ctx.stopping()`. When the run is dropped and the channel closes, `stopping()` stays false, so a blocking loop can hang (0421 fixed its own CI hang locally). Want: `Ctx::stopping()` true when the channel is closed; one test per loop kind.
3. (0421, 0425) The web UI has no text for the event kinds `rtnl` and `dhcp_lease`: show a short EN and natural UK line (no MAC, no LAN address). UI chain (design 4.1 rule 3).
4. (0420 worker) The UK host-stall sentence shows the layer code instead of words. Want: the same words as the EN sentence.
5. Design docs/design/EVIDENCE-AND-CANARY.md 1.3: state that periodic data (0422 counters) is its own `Record`, not an `EventKind`.

## Done when

- [ ] Items 1-4 each have a test red on base; golden diff none.
- [ ] EN and natural UK; CHANGELOG `Unreleased`.

## How to check

Full CI on the CI host; local golden check; for item 1 one real ntfy message on a test topic (owner).
