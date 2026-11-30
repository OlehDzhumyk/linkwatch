---
id: 0142
title: R1: redaction leaks a secret written as `key =value` (review of 893adbd..f7b6fa5)
status: done
priority: p0
size: xs
depends: 
branch: t3/redact-key-value-separator-leak
---

## Why

The support pack leaks a secret when the separator is glued to the value and not to the key.
`redact/paths.rs` sets `key_pending` after a bare key (`password`), but `is_separator_token`
accepts only a token that is exactly `=` or `:`. The token `=hunter2` is scanned as a plain
token, `secret_at` finds no key in it, and the value is copied as it is.

Failing inputs (Standard and Strict), each keeps `hunter2`:
- `login password =hunter2 failed`
- `wifi psk :hunter2 ok`
- `{"password" :"hunter2"}`
- `x-api-key =zzz` (compound weak key, strong by rule)

Files: `src/support_report/redact/paths.rs`, `src/support_report/redact/tests.rs` only.

## Done when

- [x] After a pending key, a token that starts with its separator (`=`, or `:` after a strong key)
      and has more text masks that text as a value: unquoted up to a `VALUE_STOPS` char, quoted
      up to the closing quote (an open quote goes on into the next tokens, as today).
- [x] The four inputs above are rows of `query_secrets_bearer_and_password_are_removed`; each row
      fails without the fix.
- [x] A plain sentence still passes unchanged: `the key =5 here` is not masked (weak key, not
      compound, not quoted), `tokens =5` is not masked (not a key word).
- [x] No golden file changes.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes.
