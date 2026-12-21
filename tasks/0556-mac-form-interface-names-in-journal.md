---
id: 0556
title: MAC-form interface names are aliased in the journal
status: todo
priority: p1
size: s
depends: 0555
branch:
---

## Why

Report 0555: an interface named `wlx<12 hex>` holds its MAC address. Journal lines at INFO and above print the name as it is.

## Done when

- [ ] Each INFO, WARN and ERROR line that prints an interface name uses `lw_model::iface_alias`. The list is in report 0555 (lw-run, lw-sense).
- [ ] A test with a `wlx` name fails when a line prints it.

## How to check

Full CI on the CI host. No golden change. Model: Opus (privacy path).
