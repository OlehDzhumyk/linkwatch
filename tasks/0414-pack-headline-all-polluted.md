---
id: 0414
title: Pack headline when every point is polluted
status: todo
priority: p3
size: s
depends: 0413
branch:
---

## Why

0413 worker report (2026-12-08): in a 2+-session pack where every point is polluted (`compare::is_polluted`), the pack headline says "Waiting for enough samples to classify path health". It names no layer (no false blame), but for a finished recording it reads wrong. Want: a headline that says every measuring point was busy or faulty, so no point can confirm a network fault. Needs a new headline code in `verdict::headline`, the pack text EN and natural UK, the web UI locales. Kind: behaviour change (one sentence). Model: Sonnet.

## Done when

- [ ] (also review 0413 r1 f2) Row red on base: 2+ sessions, all polluted -> the new headline code, not `waiting`.
- [ ] One clean point, or one session -> headline unchanged; golden diff none.
- [ ] Every surface: headline, Markdown, support pack EN and UK, web UI locales, ts-rs bindings if a type changes; CHANGELOG.
- [ ] Owned files: 

## How to check

Full CI; local golden check.

