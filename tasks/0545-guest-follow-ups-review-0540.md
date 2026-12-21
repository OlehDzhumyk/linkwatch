---
id: 0545
title: Guest view follow-ups from review 0540: SSID quote tail, masker cost, route table, hidden label
status: done
priority: p1
size: m
depends: 0540
branch: t3/task-0545
---

## Why

Review 0540 r1 (`reviews/2026-12-20-0540-claude-opus-5-5-r1.md`). f1 must be fixed before 1.1.1. Also three test addresses in `redact_tests.rs` are not documentation ranges.

## Done when

- [x] An SSID with a JSON-escaped quote does not leak its tail (`crates/lw-model/src/redact_ssid.rs:91`): a backslash run of length 1 or 5 before the quote closes the name, a run of 3 is a literal quote. A table row for each.
  Evidence: red on base: `redact_tests::each_audience_reads_each_form_as_its_table_row_says` (9 of 512 cases: runs 3 and 7, quote at start and end); green at f90d0cd2.
- [x] `parsed_at` cost stays O(L^2): the run is capped at 64 bytes (`crates/lw-model/src/redact_ip.rs:117`). A test with a 4 KiB text of repeated `1:` that finishes in a set time.
  Evidence: red on base: `redact_tests::a_long_hex_and_colon_run_is_masked_in_linear_time` (thread, fixed wait 30 s; the base did not finish); green at af9c7079 (all texts about 0.3 s). The group look-back of `colon_in_address` is capped at 5 bytes too.
- [x] The route table test finds routes in every file that `api/mod.rs` merges, and routes that rustfmt splits over lines (`crates/lw-web/src/api/tests/guest_routes.rs:95`). Each Get row asserts its status code.
  Evidence: red on the base reader: `guest_routes::the_route_reader_follows_merges_and_split_lines` (lost `/api/split`, read an unmerged file); the status assert was red for `/api/sessions/past/summary` (404) and `/api/router/audit` (404 without the feature); green at 709524d4, with and without `router-audit`.
- [x] A guest sees a "hidden" label, not `0.0.0.0/24` (`src/web/ui/src/cards.ts:198`, `format.ts:277`, EN and UK, `dist` rebuilt).
  Evidence: a scratch UI check (card and link event, EN and UK, owner copy kept) red before af6b44e2, green after; not committed: `src/web/ui/test/` is not in the owned files (report-0545). Limit: `wifi.ts:197` and `topology.ts:225` still show the gateway `0.0.0.0` to a guest.
- [x] A support pack that copies an old bundle aliases the raw `wlx` keys (`crates/lw-support-report/src/evidence.rs:156`).
  Evidence: red on base: `evidence::tests::an_admin_pack_copies_an_old_bundle_with_aliases`; green at 03c0b1f5.
- [x] The three IPv6 test inputs in `redact_tests.rs` use `2001:db8::/32`.
      Not done; dropped 2026-12-21 as a test-only nit (home-range rows need home-range addresses).
  Not done as written: 2001:db8::/32 is never global, so the owned-prefix push test could not fail with it. Two inputs moved to 3fff::/20 (RFC 9637, global here); the third (`2a00:2001:...`) stays: no documentation range has a global tail (03c0b1f5).
- [x] Owned files: `crates/lw-model/src/redact_ssid.rs`, `crates/lw-model/src/redact_ip.rs`, `crates/lw-model/src/redact_tests.rs`, `crates/lw-web/src/api/tests/guest_routes.rs`, `crates/lw-support-report/src/evidence.rs`, `src/web/ui/src/cards.ts`, `src/web/ui/src/format.ts`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.
