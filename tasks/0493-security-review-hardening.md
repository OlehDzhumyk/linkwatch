---
id: 0493
title: "Release security review: sign-in rate limit, speed test redirects, config secrets, live slots"
status: done
priority: p1
size: m
depends:
branch: t3/w102-0493
---

## Why

Release security review 2026-12-10 (.git/handover/release-review-security.md, verdict APPROVED
8/10, no must). Shoulds 1, 3, 4 are reachable by a LAN peer with no credential or leak the owner
token by one paste. Kind: security. Model: Opus.

## Done when

- [x] S1: wrong tokens (POST /signin, `?token=`, Bearer) are counted per peer IP; after N per window (constants in `crates/lw-web/src/limits.rs` with a reason, for example 10 per minute) the reply is 429 with `Retry-After`; one `warn` line per IP per window, no value. Test: the N+1th wrong try gets 429; a right token after the window works.
- [x] S3: the speed test refuses a redirect whose resolved address is not global (`HostRole::of_scope`), error `redirect_to_local`; one row in the `resolve_location` table.
- [x] S4: `linkwatch config` prints `"<hidden>"` for `web.token`, `alerts.bearer_token`, `alerts.webhook_url`, `router.nvd_api_key`; `--show-secrets` prints them; test: output has no planted token. README.md and FEATURES.md lines updated.
- [x] S6: readers that are not the owner use at most `MAX_SSE - 4` live slots; test: 16 guest streams, the owner still gets a stream.
- [x] S2: docs/design/web-pairing.md §4 names the pairing table limit (8 total, 2 per IP) as a known cost.
- [x] Nit 1: ADR 0018 D6 says an owner GET of a bundle marks it read (SameSite=Lax link can do it; harm: badge only).
- [x] Nit 3: INSTALL.md security part names `ping_group_range` and the host-wide `rp_filter`/`arp_*` values.

## Decisions (coordinator, owner may revert)

r1 f1 hop-0 IP pin; f2 full IPv6 address; f4 no eviction when full; f6 documented limit; f5, f8 -> 0492.

## Owner decision

- S5: TLS for ntfy and NVD uses `rustls-rustcrypto =0.1.0-pre.0` (not audited). Coordinator recommendation: record the risk in an ADR now; change the provider after 1.0 (ring is already in Cargo.lock through rustls-webpki).

## How to check

`ak check fast`; full CI.
