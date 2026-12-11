---
id: 0479
title: "linkwatch check speaks Ukrainian too (a language choice for every check item)"
status: done
priority: p2
size: s
depends: 0473
branch: t3/w91-0479
---

## Why

Batch 1 (task 0473) added a check line for skipped tethering links in English only. No `linkwatch check` item has a UK text today and `check` has no language choice, while the web UI and the support pack are EN and UK (AGENTS.md "Hit every surface": strings).

## Done when

- [x] `linkwatch check` picks the language like the other CLI surfaces (flag or locale; the same rule as the support pack), default English.
- [x] Every check item, including the 0473 tethering line, has a natural UK text (never Russian); one test per item pair.
- [x] CHANGELOG line.

## Decisions

- The language comes from a `--lang en|uk` flag on `check`, with the type and default of
  `support-report --lang` (`support_report::SupportLang`, default `en`). There is no locale
  detection.
- The words come from one table per item code (`crates/lw-check/src/text/*.rs`, EN and UK side by
  side, filled by named `{slots}`), not from an `if lang` in each check. A check returns a `Line`:
  the English `Item` (start check and web read it, unchanged) and the phrases that render it in
  either language at print time.
- The tags `ok`/`info`/`WARN`/`FAIL` and `GO`/`NO-GO` stay as they are in both languages (fixed
  tokens that scripts and docs/ADVISOR.md name).
- The English words of the readiness rules stay in `lw_config::RULES`; their Ukrainian words are in
  `text/rules.rs`, one row per code, held complete by a test.
- Raw facts stay as they are in both languages: OS error text, interface names, addresses, numbers,
  and words that come from other crates (the readiness `why`/`fix` of credentials, web guests,
  retention). Follow-up if the owner wants those in Ukrainian too.

## How to check

Full CI on the CI host.
