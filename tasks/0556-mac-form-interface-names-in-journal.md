---
id: 0556
title: Journal and path text follow-ups of 0555 (MAC-form interface names, open errors)
status: doing
priority: p1
size: s
depends: 0555
branch: t3/task-0556
---

## Why

Report 0555: an interface named `wlx<12 hex>` holds its MAC address. Journal lines at INFO and above print the name as it is.

## Done when

- [ ] Each INFO, WARN and ERROR line that prints an interface name uses `lw_model::iface_alias`. The list is in report 0555 (lw-run, lw-sense).
- [ ] `crates/lw-run/src/lib.rs:321` "cannot create <data dir>" holds no data directory at INFO and above.
- [ ] A terminal user sees which argument or data directory failed: `compare` and `support-report` (review 0555 r2 f1), the lock errors (f2).
- [ ] A test with a `wlx` name fails when a line prints it.

## How to check

Full CI on the CI host. No golden change. Model: Opus (privacy path).
