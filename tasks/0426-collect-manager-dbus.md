---
id: 0426
title: Network manager reasons over D-Bus (NetworkManager, wpa_supplicant, iwd, networkd)
status: todo
priority: p3
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N15, gap G11.
Who changed the link (NetworkManager, wpa_supplicant, iwd, networkd, the user) is not recorded.
Their D-Bus signals give state and reason codes without free text. A pure Rust D-Bus crate is
needed. Model: Opus (new dependency). Kind: collector.

## Done when

- [ ] Step 1: a short note on the D-Bus crate (pure Rust, maintenance, size, `cargo deny`); stop for the coordinator if it fails.
- [ ] Device state and reason of NetworkManager; disconnect reason of wpa_supplicant or iwd; link state of networkd; stored as codes with ms time; no SSID.
- [ ] Without a system bus or a manager: "not seen", no error loop.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/managers*.rs, Cargo.toml, Cargo.lock, deny.toml, crates/lw-run/src/**, crates/lw-model/src/**, testdata/compat/**, CHANGELOG.md, tasks/0426-*.md

## How to check

Full CI on the CI host; `cargo deny check`.
