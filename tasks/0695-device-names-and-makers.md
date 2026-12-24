---
id: 0695
title: "Names from the DNS server of the home network, and the maker of a device"
status: todo
priority: p1
size: m
depends: 0694
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 4.2 and 4.3. D2 a: labels, and one question per device and day to the DNS server of the home network.

## Done when

- [ ] One PTR question per device and day, at most 1 per second and 64 per day, 900 ms, no second try. A test counts them.
- [ ] The question goes only to a DNS server in the subnet of the path. A test with a public server: no packet.
- [ ] Only at home with a yes. In another network no question, also with the sweep switch on (test).
- [ ] `clean_name` has a table test: control characters, HTML, quotes, right-to-left marks, a name of 300 bytes, a name without a letter, a name with a dot, an empty answer.
- [ ] The maker comes from the file of the installed systemd, line by line, only for a new MAC that is not private. No file: missing. The report says which distributions of the CI and the lab have the file.
- [ ] A name in a hidden network is never stored.

## How to check

The tests; the checks of AGENTS.md "Verifying".

Files you own: new `crates/lw-sense/src/device_name.rs`, new `crates/lw-sense/src/maker.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-run/src/device_history_task.rs`, `crates/lw-run/src/device_history_task/**`, `CHANGELOG.md`, `tasks/0695-*.md`
