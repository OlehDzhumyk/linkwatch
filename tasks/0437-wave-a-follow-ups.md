---
id: 0437
title: Wave A follow-ups: ntfy plain body, observer stop on a closed channel, UI text for rtnl and dhcp_lease events, UK stall sentence
status: dropped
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
6. (0421 r1 f1) The first rtnetlink snapshot can time out at a busy start: one `not_seen`, then no events for days. Want: retry `open` every 60 s; write `not_seen` once (crates/lw-run/src/rtnl_task.rs:43).
7. (0421 r1 f2) A link that goes down inside lost kernel messages and stays down gives only `gap`. Want: compare the new snapshot with the old state and write the differences after the `gap` (rtnl_events/tracker.rs:55).
8. (0422 r1 f1) Wi-Fi, or a cable port without carrier, lists `speed_mbps` and `duplex` in `not_seen` every 10 s. Want: `not_seen` only when the file does not exist (run_counters.rs:90).
9. (0422 r1 f2) With `intervals.host_s = 0` the counters task still writes a host line every 10 s. Coordinator decision: start it only when `host_s > 0` (session_run.rs spawn_tasks).
10. (0425 r1 f3, after the analyzer freeze) `dhcp_server_changed` still comes from lw-security `rogue_gateway` via `link::dhcp_server` (networkd only); the lease reader is the second path. Want: one path.

Part A done on t3/w52-0437a: items 1, 5, 6, 7, 8
Item 3 done on t3/w87-ui: `events.ts` (`rtnlText`, `leaseText`; the event list and the System
events), test `src/web/ui/test/event_kinds.mjs`. Lines name the change and the lease parts, never
the MAC hash or an address; a change code of a newer server shows as its code.

Batch 3 done on t3/w86-batch3: items 2, 4, 9. Item 3 goes to the UI batch; item 10 stays open.

## Decisions

- Item 2: `Ctx::stopping` and the three blocking tasks (journal, rtnl, sentinels) use one
  `stop_wanted` in lib.rs: a closed stop channel is a stop. Test per loop kind: a blocking loop
  that asks `Ctx::stopping` (host, a Wi-Fi loop that waits for a path), an async loop with
  `sleep_or_stop` (LAN), an async loop with `wait_for` (counters). The rtnl, journal and sentinels
  loops have their own tests.
- Item 4: the UK sentence takes the words of `verdict.<code>` in `locale_uk.ts`, lower case, in
  «»; the EN sentence keeps the code (its text is pinned by the headline tests).
- Item 9: the counters task starts with the host task, only when `host_s > 0` (coordinator); it
  also stops the link counters at `host_s = 0`.

## Done when

- [ ] Items 1-4 and 6-9 each have a test red on base; golden diff none.
- [ ] EN and natural UK; CHANGELOG `Unreleased`.

## How to check

Full CI on the CI host; local golden check; for item 1 one real ntfy message on a test topic (owner).

## Dropped

Merged into 0516 (owner yes, 2026-12-21).
