---
id: 0260
title: R6j: redaction masks a bearer credential on the next line and after a spaced = (after 0247)
status: done
priority: p1
size: xs
depends: 0247
branch: t3/0260-redaction-matrix-fixes
---

## Why

Found by the 0247 worker (random comparison of 334,406 inputs, old against new redaction).

1. Regression of 0247 item 3 (a line break ends the wait for a credential): `bearer:` with the
   value on the next line is no longer masked (576 of the 581 inputs that show the test secret more
   often). The rule must keep `Authorization: Basic\nHost: x` as it is (a first word that ends with
   `:` is a new header), but mask a next-line value that is not such a word, as `Authorization:` does.
2. Old leak: `bearer = S` (spaces around `=`) gives `bearer [redacted-token] S`.

Model: Sonnet. Kind: behaviour change (redaction only).

## Done when

- [x] Rows in the 0171/0247 matrix (`redact/tests/matrix.rs`) for both inputs fail on master and pass
  after the fix, at Standard and Strict; the control rows do not change; full CI passes.

## How to check

Device CI (task 0248).
Files you own: `crates/lw-support-report/src/redact/**`, `CHANGELOG.md`, `tasks/done/0260-*.md`.

