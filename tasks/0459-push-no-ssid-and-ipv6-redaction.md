---
id: 0459
title: Push alerts: no SSID in the evil_twin text, redact IPv6 (link-local, ULA, home prefix) (review 0456 f1, f2)
status: done
priority: p1
size: s
depends: 0456
branch:
---

## Why

Review 0456 r1 (reviews/2026-12-09-0456-claude-opus-5-5-r1.md). f1: the `evil_twin` push still has the SSID in clear text (`crates/lw-security/src/lib.rs:145`); the 0456 decision says full details stay in the local record only, and an ntfy topic can be on a public server. f2: `crates/lw-notify/src/redact.rs:15` redacts IPv4 only; an IPv6 link-local address holds the MAC (EUI-64), ULA and the home /64 prefix name the home. Also f4: the 180-character cut of the title happens before RFC 2047 encoding (cut after encoding or cut by encoded length). Kind: behaviour change (push text). Model: Sonnet.

## Done when

- [x] The push for `evil_twin` says "our network" (or the role word) and no SSID; the local record keeps the full text. Test with a placeholder SSID.
- [x] `redact` replaces IPv6 link-local (fe80::/10), ULA (fc00::/7) and any address in an IPv6 prefix the host owns with a role word; public IPv6 stays. Test rows, also an address in brackets with a port.
- [x] A long non-ASCII title stays under one bound in header bytes after encoding. Test.
- [x] No token, MAC, LAN address or SSID in any push body or title (one table test over all alert kinds).

## How to check

Full CI on the CI host; red rows on base.

## Follow-ups

- The SSID cut reads the text `our SSID "..."` that `lw-security` writes (a test there pins it). A
  structured push text (the detector gives a push text next to the detail) needs a field in
  `EventKind` or `AlertMsg`; both are shared files of this wave.
- The owned-prefix list is read from `/proc/net/if_inet6` per push (Linux only; no file gives no
  prefix). A prefix that the router hands out and the host does not own is not known.
