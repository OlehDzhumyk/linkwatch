---
id: 0482
title: "Review nits of batches 2 and 4 (UI words, styles, tests that check too little)"
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Open nits from reviews/2026-12-10-0480-claude-opus-5-5-r1.md, 0377 r1, 0261 r2, 0152 r4, 0437 r2,
0461 r2. Kind: cleanup. Model: Sonnet.

## Done when

- [x] 0461 r2 f4: a style for the Now canary line (`.canary-live.warn`) and a slot in index.html.
- [x] 0461 r2 f5: EN and UK not healthy line without the repeated host and the two brackets.
- [x] 0461 r2 follow-up: if a lower tone for a not healthy alert is wanted, Rust decides it once
      for ntfy and web (`AlertEntry.urgent`); else close this line.
      Closed (task 0504): no owner request for a lower tone. The web row keeps the tone of the
      alert kind (`ALERT_SEVERITY[a.kind]`, the 0461 r2 f1 fix), so ntfy and web agree. A later
      wish goes to Rust as written above, never to the UI.
- [x] 0261 r2 f1: the "two measured paths" row checks the "weakest path" note.
- [x] 0437 r2 f1: the UK "lease seen" row uses words that the "not seen" line does not have.
- [x] 0437 r2 f2: the tone and category of rtnl and lease change codes come from Rust, or the task
      says why the UI table is formatting only.
      Why formatting only (task 0504): `RTNL_WARN` and the lease `server` -> warn rule
      (src/web/ui/src/events.ts) give only the colour and the filter group of an event row. No
      verdict, finding, alert or notice reads them, and no other surface shows these events. When
      Rust gives a severity (lw-security `rogue_gateway`, tasks/0437 item 10), the UI reads it and
      drops this list.
- [x] 0152 r4 f2: a self-test row for the `function` form in tools/test_check_scenarios.py.
- [x] 0480 r1 f2: `changed_sections` compares `with_absent_keys(stored)`.
- [x] 0377 r1 f1: the dBm parity table file location (lw-core reads a UI test file): keep with a
      reason, or move it to testdata/.

Part A done on t3/w89-batch5: 0152 r4 f2 (self-test row), 0480 r1 f2 (fix and row), 0377 r1 f1
(kept beside the UI test; reason in crates/lw-core/src/verdict/dbm.rs test comment).
- [ ] 0403 r2 f4: the paths.rs:91 comment names the `speedtest_tests` and `verdict_input_tests` harnesses.
- [ ] 0403 r2 f3: one on_time row feeds own bad ticks through `OnTimePath::feed` (a wiring check).
- [ ] b7 follow-up (0428 r1 f7): a mark is lost without a message when the store queue is full (counted as DroppedRecords); marks waiting for their trigger are lost when the mark task restarts. Decide how a lost mark is reported.
- [ ] b7 follow-up (0428 r1 f3): `linkwatch analyze` Markdown has no `--lang` flag (marks table English only).
- [x] Owner 2026-12-10: two `docs/LIMITS.md` rows. (a) Captive portal (public Wi-Fi with a sign-in or accept page): until the page is accepted, results blame the internet path; detection is task 0231 (after 1.0). (b) A computer that moves between networks: each network change splits the session (design target-network T6, T7); linkwatch measures joined networks only and is not a walking survey tool.

## How to check

`ak check fast`; UI check and build; full CI.

## Dropped

Merged into 0516 (owner yes, 2026-12-21).
