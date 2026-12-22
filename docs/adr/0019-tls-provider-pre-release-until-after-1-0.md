# 0019. The TLS provider stays the pinned pre-release `rustls-rustcrypto` for 1.0; a change to `ring` comes after 1.0

* Status: decided by the coordinator 2026-12-10 on the owner's mandate (owner may revert).
  Decision 3 done in task 0495, 2026-12-22: the provider is `ring` (section "Update" below)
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

## Update 2026-12-22 (task 0495): the provider is `ring`

1. `crates/lw-tls` turns on the feature `ring` of `rustls` and names the provider in the code.
   `rustls-rustcrypto` is gone from `Cargo.toml` and `Cargo.lock` for every target. Decisions 1 and 2
   above, and context 2 and 4, are history.
2. The certificate checks are the same: `webpki-roots`, no custom verifier. Tests in
   `crates/lw-tls/src/tests.rs` refuse an unknown CA, another host name and an expired certificate.
3. `ring` has C and assembly parts, so context 5 no longer holds: a build with `cve` or `alerts` needs
   a C compiler. Without a setting, `cc` looks for `x86_64-linux-musl-gcc` and
   `aarch64-linux-musl-gcc`, and the musl builds fail. Both targets build with
   `CC_x86_64_unknown_linux_musl=gcc`, `CC_aarch64_unknown_linux_musl=clang` and `rust-lld` as the
   linker. They need no musl or arm64 C library.
4. Cost for the macOS and Windows work: `ring` compiles C also in `cargo check`. A cross check without the SDK of
   the target fails (seen on the Linux CI image for both targets, on a Mac for `x86_64-pc-windows-msvc`). So
   `scripts/check-portable.sh` leaves out `lw-tls`, `cve` and `alerts`; task 0612 checks them on native runners
   (docs/design/platform-seam.md, section 6).
5. `aws-lc-rs`, the default provider of `rustls`, was not taken: it is not in the tree, and its C build
   is larger. OpenSSL stays banned (`deny.toml`).
