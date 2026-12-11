---
id: 0247
title: Q13: the support pack masks the whole Authorization value, with any scheme or none (open leaks after 0171)
status: done
priority: p1
size: xs
depends: 0171
branch: t3/implement-brief-0247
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

Review 6 (quality items 3 and 7) adds two more spellings of the same class:
- a scheme word after another strong key: `token=Bearer abc.def.ghi` gives
  `token=[redacted-token] abc.def.ghi`; `proxy_auth: Basic dXNlcjpwYXNz` keeps the credential
  (`paths.rs:132-138`, `:395-397`). Mask the credential after a scheme word for every strong key;
  add rows (strong key x scheme) to `KEYS` in `tests/matrix.rs`.
- `secret_next` stays on after a line break for `Basic` and `Bearer` (0171 fixed only `Digest`):
  `Authorization: Basic\nHost: x` gives `...Basic\n[redacted-token]: x` (`paths.rs:148-155`).
Subtraction (review 6): `AuthKey` and `key_pending` are two state machines for "key, then
separator"; one is enough if it stays simple.

Model: Sonnet. Kind: behaviour change (redaction only).

## Done when

- [x] The new matrix columns fail on the old code and pass after the fix; control rows unchanged; CHANGELOG Fixed; full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0247 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/redact/**`, `CHANGELOG.md`, `tasks/done/0247-*.md`.

