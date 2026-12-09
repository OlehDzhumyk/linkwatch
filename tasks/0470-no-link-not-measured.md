---
id: 0470
title: Time without link counts as not measured, with a coverage line (owner 2026-12-09)
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: on the lab, Ethernet had about 4 h with no link and the availability still showed 99.999%. Owner choice: time with no link is "not measured", not up and not down. Availability is computed over measured time only, and a coverage line says how much time was measured and why the rest was not (no link, gaps).
This changes report output (Markdown, web UI, support pack): needs a short spec with the owner's yes before the brief. Analyzer frozen: no new Verdict or Attribution.

## Done when

- [ ] Spec (coordinator, Opus) with the owner's yes: where availability is computed, the coverage text EN and UK, golden diff expected.
- [ ] Availability excludes no-link time; a coverage line shows measured / total and the no-link time per path.
- [ ] Every surface: Markdown report, web UI, support pack; `locale_en.ts`, `locale_uk.ts`.
- [ ] Golden diff explained entry by entry.
- [ ] Owned files: (coordinator sets them in the brief)

## How to check

Full CI on the CI host; local golden check; a fixture with a long no-link stretch shows the coverage line.

