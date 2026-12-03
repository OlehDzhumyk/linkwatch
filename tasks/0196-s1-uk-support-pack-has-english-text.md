---
id: 0196
title: S1: the Ukrainian support pack has English text in findings, tables and notes
status: done
priority: p2
size: m
depends: 
branch: t3/support-pack-limits-ukrainian
---

## Why

Live-data test of master (cd54699): `support-report --lang uk` (checked: audiences isp,
landlord and admin in `md`; `text` shows only the incident log lines with raw state codes). The title, the methodology and the "ruled out" lists are Ukrainian. These parts
are English:

- Every "Key findings" bullet (the finding `Msg` text: "never had link ...", "available ...%",
  "stalls ...", "Router WAN packet rate ...", "Observer: ...", "Of N network incidents ...").
- Table headers: "Point", "Path", "Hours", "Avail", "Outages/h", "Router RTT", "Net RTT",
  "Start (UTC)", "Local time", "Dur (s)", "State", "Cause", "Detail".
- The `> **Note:**` label, the "Detail" text ("signal dropped to ... dBm (usual ...)").
- Raw codes in cells: `wan_down`, `lan_down`, `single_path`.

The pack goes to a landlord or an ISP in Ukrainian. AGENTS.md: UI strings in `locale_en.ts` and
`locale_uk.ts`, natural Ukrainian, never Russian. The pack i18n (`support_report/i18n*`)
translates some strings and passes the rest through as English `Msg::text`.

Failing input (synthetic): any one-path session with one outage and one micro-drop;
`--lang uk --format md`. Expected: no line of the body (outside proper names, units and
interface names) in English. Test: for `--lang uk`, a check that the body has no English word
from a short list of the strings above.

Model: Sonnet. Kind: behaviour change (strings). Natural Ukrainian: ask the owner to read the
new strings before merge (a person decides the wording).

## Done when

- [x] Findings, table headers, the note label, details and state and cause names are Ukrainian in the pack, for every audience and format (check `html` too).
- [x] A test with the synthetic session fails on the old code and passes now.
- [x] The English pack does not change (`snapshot` and golden files stay the same).
- [x] Message codes, not text matching, select the Ukrainian string; a missing code falls back to English and a test lists the fallbacks (zero is the goal).

## How to check

`TARGET_VOLUME=lw-target-0196 scripts/ci.sh --docker` passes.
