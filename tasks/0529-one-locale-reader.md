---
id: 0529
title: "One locale reader for Rust crates; push and check texts from locale keys"
status: dropped
priority: p3
size: s
depends: 0521
branch: t3/task-0529
---

## Why

Review 0521 r1:
- f1: `crates/lw-run/src/host_push/locale.rs` `parse()` is a byte-equal copy of
  `crates/lw-support-report/src/i18n/catalog.rs`; `fill()` is almost the same. One rule in two places.
- f2: `scripts/verify-changed.sh` `UI_USERS` has no `lw-run`; a locale-only change does not select its tests locally.
- f3: `docs/ARCHITECTURE.md` names only `lw-web` as a reader of `src/web/ui`.
- f4: `locale_uk.ts` uses "джиттер" once; other keys use "джитер" (and the phrase needs a dash for the omitted verb).
Also from 0521: a host condition that clears while the service is down gets no "cleared" push (needs `lw-sense`); decide whether it is worth a fix.

## Done when

- [x] One locale reader (parse, fill) in a lower crate; `lw-run` and `lw-support-report` use it; no copy remains.
- [ ] `UI_USERS` lists every crate that reads the locale files; ARCHITECTURE names them.
- [ ] "джитер" spelling and dash fixed; dist rebuilt.
- [ ] A decision line for the "cleared during downtime" case (fix, or documented limit).

- [ ] Review 0520 r1 f1: in a build without the `alerts` feature, `check` does not say pushes go out (lw-check learns the feature, e.g. from lw-run).
- [ ] Review 0520 r1 f2, f4: UK check texts say "сповіщення", not "push"; the test push text (`crates/lw-run/src/alert_test.rs`) comes from locale keys like the host pushes; no literal backticks in the push body.

## How to check

`git grep -n "fn parse" -- crates/*/src/**/locale* crates/*/src/i18n` finds one reader; the checks of AGENTS.md "Verifying".

## Dropped

2026-12-25: 2 of 5 boxes are done; the others moved to 0537 and 0599
