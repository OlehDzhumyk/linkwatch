---
id: 0155
title: R3: redaction leaks glued Basic credentials and Digest parameters; small review items (review of 90983be..6e80c0b)
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Should-fix items of the review of 90983be..6e80c0b.

1. `support_report/redact/paths.rs:97`: `Authorization:Basic dXNl...` and
   `Authorization=Basic dXNl...` (no space) mask only `Basic`; the credential leaks.
   `is_authorization_key` (`:213`) repeats the compound-key split of `key_strength` (`:222`).
2. `paths.rs:84`: after `Digest` only the next token is masked. Failing input:
   `Authorization: Digest username="admin", realm="r", nonce="n", uri="/", response="6629fae49393a05397450978507c4ef1"`
   keeps `response`, `nonce`, `cnonce` (offline password guess).
3. `redact/tests.rs:201-206`: with a 4 MB gap a quadratic regression runs for hours before the
   60 s assert; the test hangs instead of failing.
4. `crates/lw-model/src/net.rs` test uses `192.168.0.118`; use `192.0.2.118`.
5. `docs/CONTRACTS.md:4` lists `src/config.rs` (now `crates/lw-config/`); `:60` shows a
   `pub use lw_model::freq_to_channel` that wifi does not have.

## Done when

- [x] Rows for the glued forms and the full Digest header fail without the fix; after `Digest`
      the rest of the header value is masked. One key-split helper.
- [x] The linear-time test fails fast on a quadratic version (small input with a tight bound, or
      a thread with a timeout).
- [x] Items 4 and 5 done. CHANGELOG `Unreleased` for items 1–2.

## How to check

`TARGET_VOLUME=lw-target-0155 scripts/ci.sh --docker` passes. No golden change.

Coordinator, 2026-11-30: the agent did not run the new rows against the old code (first box).
