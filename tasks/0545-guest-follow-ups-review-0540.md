---
id: 0545
title: Guest view follow-ups from review 0540: SSID quote tail, masker cost, route table, hidden label
status: todo
priority: p1
size: m
depends: 0540
branch:
---

## Why

Review 0540 r1 (`reviews/2026-12-20-0540-claude-opus-5-5-r1.md`). f1 must be fixed before 1.1.1. Also three test addresses in `redact_tests.rs` are not documentation ranges.

## Done when

- [ ] An SSID with a JSON-escaped quote does not leak its tail (`crates/lw-model/src/redact_ssid.rs:91`): a backslash run of length 1 or 5 before the quote closes the name, a run of 3 is a literal quote. A table row for each.
- [ ] `parsed_at` cost stays O(L^2): the run is capped at 64 bytes (`crates/lw-model/src/redact_ip.rs:117`). A test with a 4 KiB text of repeated `1:` that finishes in a set time.
- [ ] The route table test finds routes in every file that `api/mod.rs` merges, and routes that rustfmt splits over lines (`crates/lw-web/src/api/tests/guest_routes.rs:95`). Each Get row asserts its status code.
- [ ] A guest sees a "hidden" label, not `0.0.0.0/24` (`src/web/ui/src/cards.ts:198`, `format.ts:277`, EN and UK, `dist` rebuilt).
- [ ] A support pack that copies an old bundle aliases the raw `wlx` keys (`crates/lw-support-report/src/evidence.rs:156`).
- [ ] The three IPv6 test inputs in `redact_tests.rs` use `2001:db8::/32`.
- [ ] Owned files: `crates/lw-model/src/redact_ssid.rs`, `crates/lw-model/src/redact_ip.rs`, `crates/lw-model/src/redact_tests.rs`, `crates/lw-web/src/api/tests/guest_routes.rs`, `crates/lw-support-report/src/evidence.rs`, `src/web/ui/src/cards.ts`, `src/web/ui/src/format.ts`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.
