---
id: 0677
title: "Linux: the small values that lan-and-web-collection.md put to "later""
status: todo
priority: p1
size: s
depends: 0667, 0670
branch:
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". The proposal "later" of these rows changes to "now". None needs a new permission.

## Done when

- [ ] Rows F3 (`time_squeeze`), F4 (IPv6 error counters), F5 (PSI `full`), B11 (count of IPv4 addresses), D7 (codes and roam time of wpa_supplicant).
- [ ] Row B9 (options of a router advertisement): counts only.
- [ ] Each value is optional: "not read" is different from 0. Collect only: no finding, no golden change.
- [ ] Guests and the support pack get no address.

## How to check

Tests, each red without the change; full CI on the CI host.

Files you own: `crates/lw-sense/src/**`, `crates/lw-run/src/**`, `crates/lw-model/src/**`, `crates/lw-store/src/evidence/**`, `testdata/compat/**`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/CONTRACTS.md`, `docs/design/lan-and-web-collection.md`, `CHANGELOG.md`
