---
id: 0207
title: S2: the support pack shows what blinds the session (an ISP hop never found must not read as "the line was fine")
status: done
priority: p2
size: s
depends: 
branch: t3/support-pack-limits-ukrainian
---

## Why

Task 0201 added the session limit `sb_isp_hop_unknown`: when the ISP hop never answered, "0
line/ISP" does not mean the line was fine. The web and Markdown show it. The support pack does not
show `session_blinds` at all (it did not before either), so a letter to the provider can still read
as "the line was fine". Synthetic failing input: a session where the ISP hop never answers and the
internet drops; build the `isp` pack in text, md, html and json: no line says the hop was not found.

Model: Sonnet. Kind: behaviour change; JSON of the pack gains a field (an output, not a stored format).

## Done when

- [x] Every pack format and kind shows each session limit (EN and natural UK), from the same source as the web.
- [x] A test with the input above fails on the old code. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0207 scripts/ci.sh --docker`.
Files you own: `src/support_report/**`, `src/web/ui/src/api/**`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/done/0207-*.md`.
