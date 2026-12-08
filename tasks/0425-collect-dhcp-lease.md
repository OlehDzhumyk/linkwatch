---
id: 0425
title: DHCP lease reader (networkd, NetworkManager, dhclient, dhcpcd) and lease change event
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N13, gap G10.
Only the networkd lease is read, and only for the server address (`crates/lw-sense/src/link.rs`).
Lease start, expiry, renew failure, and a server change (router reboot) are not recorded. The
DNS list of the lease gives the provider class for 0224. Model: Sonnet. Kind: collector.

## Done when

- [ ] Readers for networkd, NetworkManager internal client, dhclient and dhcpcd lease files; read on mtime change (checked every 10 s).
- [ ] Stored: lease start, lease time, renew and rebind times, server role, DNS servers; no host name, no domain.
- [ ] A lease change event with the old and new values (roles, not addresses, for LAN).
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/lease*.rs, crates/lw-sense/src/link.rs, crates/lw-run/src/**, crates/lw-model/src/**, testdata/compat/**, CHANGELOG.md, tasks/0425-*.md

## How to check

Full CI on the CI host.
