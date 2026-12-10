---
id: 0294
title: "single_load and single_clean advise to add a cable to an Ethernet-only session"
status: blocked
priority: p2
size: xs
depends: 0300
branch: t3/w82-0294
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), architecture should-fix 8, CONFIRMED. `verdict/single.rs` texts say "connect Ethernet" for a session whose only path is Ethernet. Same defect as 0249 fixed for `single_health`. Model: Sonnet.

## Done when

- [ ] A test with one `eth0` path: no advice to add a cable (fails on Base).
- [ ] EN and natural UK text; ts-rs, `dist` if needed; CHANGELOG.
- [ ] Owned files: crates/lw-core/src/verdict/**, crates/lw-support-report/src/**, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, CHANGELOG.md, tasks/0294-*.md

## Decisions

- 0261 worker (2026-12-10): blocked. The UK text of `single_load` and `single_clean` is in
  `crates/lw-core/src/verdict/text.rs`, not in `verdict/single.rs`; the brief of 0261 did not own
  `text.rs`, and the UI texts (`vc.single_load`, `vc.single_clean` in `locale_*.ts`) belong to 0431.
- Recommended design: keep the two codes (no change of `verdict::CODES`); add the role of the
  measured path to `Single` and an arg `role` to both headlines. Wi-Fi or unknown role: the advice
  stays "connect Ethernet alongside Wi-Fi". Ethernet or other role: EN "add a second path to tell
  a fault of this path from the line"; UK "додайте другий шлях, щоб відрізнити несправність цього
  шляху від лінії". Test: one `eth0` path with `single_load` and `single_clean`: no EN or UK text
  advises a cable (`verdict/tests.rs`, `i18n/catalog_tests.rs`).

- 0294 worker (2026-12-10): Rust, UK text, support pack and Markdown done on `t3/w82-0294`.
  The headline carries the choice in the arg `advice` (`cable` | `second_path`), not the role, so
  the UK text and the page read one rule (`verdict/single.rs` `Advice::of`). Role `Other` gets
  `second_path` (no Wi-Fi to add a cable beside); unknown role (`None`) keeps `cable`.
  Blocked: the web page picks `vc.<code>` and cannot branch on an arg from `locale_*.ts` alone.
  It needs `src/web/ui/src/report.ts` (`verdictSentence`: fill `{advice_clause}` from
  `report.single_advice.<advice>`), outside this brief. Until then the page shows the cable text
  for an Ethernet path, as before.

## How to check

`TARGET_VOLUME=lw-target-0294 sh scripts/verify-changed.sh`, then full CI.
