---
id: 0270
title: UX3: a person without network knowledge sees one problem and the next step
status: done
priority: p2
size: m
depends:
branch: t3/w29-0270
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. The action is hidden in Diagnostics and is vague.
2. A DNS warning competes with the Wi-Fi headline and nothing says whose it is.
3. The first screen uses jargon (interface names, RTT, dBm).

## Done when

- [x] Write a short spec of the first screen and get the owner's yes before code.
- [x] (design 0417 section 3.0) The spec shows the canary question (where, when, how long) and the canary health mark of 0435 next to the answer; "canary not healthy" blames no network.
- [x] Owned files: src/web/ui/**, crates/lw-core/src/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

## Step 1 (design, 2026-12-08)

Spec: [docs/design/first-screen.md](../../docs/design/first-screen.md); mockup:
[docs/design/first-screen.html](../../docs/design/first-screen.html) and `first-screen-*.png`.
Owner approved the mockup (2026-12-08). Decisions: 1a short live sentence first; 2a one alert line in the
hero (the web banner shows also without ntfy); 3a next-step words in UI locale keys `next.*`.

## Step 2 plan (after the yes)

Files: `src/web/ui/index.html` (hero parts 1-9, no separate outage banner), `src/web/ui/src/now.ts`
(`renderHero` splits into title, sentence, when, next step, extra lines), new
`src/web/ui/src/next_step.ts` (title key to `next.*` key: one text per title, no rule),
`src/web/ui/src/topology.ts` (simple strip: role words, no numbers; DNS follows the headline
tone; today's strip goes into Details), `locale_en.ts`, `locale_uk.ts` (keys of spec section 4,
without `canary.*`, which 0435 adds), `style.css`, `dist`, `CHANGELOG.md`. No Rust.

Tests (`src/web/ui/test`, fake status and report, synthetic):

1. Wi-Fi state: the first sentence has no interface name and no "dBm" or "ms"; the next step is
   `next.wifi_problem`; the report sentence with dBm is in Details only.
2. Open alert: one alert line in the hero, and no second element with the alert body above it.
3. Outage ended 2 min ago: title "All OK" and the last outage line with "ended 2 min ago".
4. Stall view (`host_stalled`): the next step is `next.canary_bad`; no `next.<layer>` text and no
   red hop beyond "This device".
5. DNS fails on the Wi-Fi path under a Wi-Fi headline: the Internet hop has no warn tone.

## Owner questions (all answered: a)

1. **First sentence.** a) Recommended: the short live sentence (`hero.live.*`) first; the report
   sentence (may hold dBm or an interface name) in Details. b) Keep the report sentence first and
   drop its numbers. Reason for a: the words exist, and no headline text changes.
2. **Open alert (0420).** a) Recommended: one line in the hero ("Alert sent at 14:12."); the
   full text stays in the event list. b) Keep the separate banner above the hero. Reason for a:
   one problem on the first screen; the banner repeats the hero.
3. **Next-step words.** a) Recommended: UI locale keys `next.*`, one per title. b) A Rust
   catalogue in `verdict/text.rs`, so alerts and statistics can say the step too. Reason for a:
   no new rule and no Rust in step 2; b can come later with 0429 if the owner wants the step in
   alerts.

## Step 2 state table (hard cases)

| Case | Title | Next step | Extra line | Simple strip |
|---|---|---|---|---|
| All OK, outage ended 2 min ago | All OK | `next.all_ok` | last outage, "ended 2 min ago" | live tones |
| Open alert and a live problem | live verdict | `next.<v>` | one alert line; alert body in Details only | headline hop |
| `host_stalled`, a path is red | stall title | `next.canary_bad` | none (alert: host wording) | This device red, the rest grey |
| DNS fails on Wi-Fi under a Wi-Fi headline | Wi-Fi problem | `next.wifi_problem` | none | Internet not warned; "DNS fails" in Details |
| No data yet (first seconds) | Unknown | `next.unknown` | none | all grey |
| One path only | live verdict | `next.<v>` (+ `next.one_path`) | none | one path chip |
| No ntfy configured | live verdict | `next.<v>` | alert line shows (field of the run, not of ntfy) | headline hop |

The mapping of title to `next.*` key is in `format.ts`, not in a new `next_step.ts`: a new module
needs a line in `crates/lw-web/src/lib.rs` (`UI_MODULES`), and this step edits no Rust.
