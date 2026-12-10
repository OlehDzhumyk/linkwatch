# 0019. The TLS provider stays the pinned pre-release `rustls-rustcrypto` for 1.0; a change to `ring` comes after 1.0

* Status: decided by the coordinator 2026-12-10 on the owner's mandate (owner may revert)
* Date: 2026-12-10 (release security review, should 5; task 0495 for the change)

## Context

1. `crates/lw-tls` gives the TLS client of the two HTTPS extensions: the CVE lookup (feature `cve`,
   NVD `apiKey`) and the webhook alerts (feature `alerts`, `alerts.bearer_token`). Secrets travel
   over this stack.
2. The provider is `rustls-rustcrypto = "=0.1.0-pre.0"`. Its own note calls it a pre-release that
   is not audited. Before this ADR the risk was only in a comment in `crates/lw-tls/Cargo.toml`.
3. Certificate checks are correct: `webpki-roots`, no custom verifier (release security review,
   should 5). The risk is the crypto code, not the checks.
4. The core build (no extension features) does not pull `rustls-rustcrypto`; the gate `core-tree`
   (`.agent-kit.toml`) fails if it does. The web UI, the probes and the store use no TLS.
5. The pure-Rust provider was chosen so musl and aarch64 release builds need no C toolchain.
   `ring` 0.17 is already in `Cargo.lock` through `rustls-webpki`; it has C and assembly parts.
   Whether each release target builds with it is not checked yet.

## Decision

1. For 1.0 keep `rustls-rustcrypto`, pinned exactly. Do not bump it without a review.
2. Keep the warning in docs/INSTALL.md ("TLS and webhook tokens"): the TLS crypto of `cve` and
   `alerts` is a pre-release library that is not audited; use a webhook token that can be revoked.
3. After 1.0, task 0495 changes the provider to `ring` (the rustls default family), if every
   release target builds with it. If one target cannot, record that target and keep the pure-Rust
   provider only there.

## Consequences

- 1.0 ships no new build risk on the release targets. The two optional HTTPS features keep a
  known, written crypto risk.
- A user who does not turn on `cve` or `alerts` has no TLS code in the binary.
- Task 0495 must prove each release target builds and that the `core-tree` gate still passes.
