---
id: 0247
title: Q13: the support pack masks the whole Authorization value, with any scheme or none (open leaks after 0171)
status: todo
priority: p2
size: xs
depends: 0171
branch:
---

## Why

Found by the 0171 worker with a probe (no test in the branch). The redaction masks an
`Authorization` value only after a known scheme word (`Bearer`, `Basic`, `Digest`). Two spellings
still leak into the support pack, which goes to other persons:
- no scheme: `Authorization: S` leaks (`Authorization = S` is masked);
- another scheme: `Authorization: Token S` leaks.

A list of scheme names always misses one. Mask all of the value after `:` or `=` for the keys
`Authorization` and `Proxy-Authorization`, with any scheme or none. Extend the 0171 matrix
(`redact/tests/matrix.rs`) with a "no scheme" and an "other scheme" column; the control rows stay.

Model: Sonnet. Kind: behaviour change (redaction only).

## Done when

- [ ] The new matrix columns fail on the old code and pass after the fix; control rows unchanged; CHANGELOG Fixed; full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0247 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/redact/**`, `CHANGELOG.md`, `tasks/0247-*.md`.

