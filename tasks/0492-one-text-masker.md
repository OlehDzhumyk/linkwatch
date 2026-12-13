---
id: 0492
title: "One text masker for addresses, MACs and SSIDs (pack, push, guest view)"
status: done
priority: p2
size: m
depends: 0491
branch: t3/task-0492-on-base
---

## Why

Review 0491 r1 f4: three maskers of free text exist: lw-support-report `redact` (ip.rs, mac.rs,
ssid.rs), lw-notify `redact.rs`, and lw-web `guest_view::scrub_text`. They differ (escaped
quotes, a MAC after `:`, SSID forms `ssid=Home`, `"ssid":"Home"`, `SSID: Home`). AGENTS.md: a rule
lives in one place. Kind: privacy, refactor. Model: Opus.

## Done when

- [x] One text masker in lw-model (beside `alias_mac_names`): IPv4/IPv6 by scope, MACs (also after `:` or a hex letter, 0491 r1 f5), SSIDs in every form the three had, escaped quotes counted (0491 r1 f1).
- [x] lw-support-report, lw-notify and lw-web call it; the old three are gone.
- [x] One table test with the union of the three old test tables; owner and golden output unchanged.

## Follow-ups (0493 r1)

- f5 (done in 0492): one IPv6 scope function in lw-model (2000::/3, mapped IPv4, 6to4, 2001:db8::/32 local); lw-speed url.rs `v6_public` and lw-notify redact_v6.rs use it.
- f8: config secrets as a `Secret` newtype, or a test that lists every `Option<String>` field of `Config`.

## Follow-ups (0491 r2 nits)

- (done in 0492) Test: `evidence_list` back on `json_for` fails no test (assert no `WLX_MAC` on the list body, guest_trace_tests.rs:324); a `closing_quote` row with 3 backslashes.
- (done in 0492, 381 lines) guest_view.rs is 494/500 lines: the masker move frees it.

## How to check

`ak check fast`; full CI.

## Follow-ups (0492)

- f8 stays open (above): config secrets as a `Secret` newtype.
- A guest keeps a MAC-form interface name in free text (`wlx…`, as before 0492; the evidence routes alias it field by field). Decide whether `Audience::Guest` aliases it too.
