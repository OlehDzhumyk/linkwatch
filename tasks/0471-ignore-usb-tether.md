---
id: 0471
title: USB tethering interfaces (usb0, rndis) are not paths by default (owner 2026-12-09)
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: USB tethering interfaces (`usb0`, RNDIS, CDC-ether gadget links) can become a measured path. Owner choice: ignore them by default; a user who lists one in the config gets it measured.

## Done when

- [ ] Auto-detect and hot-add skip USB tethering links (driver `rndis_host`, `cdc_ether`, `cdc_ncm`, or name `usb*`; check the sysfs driver, not only the name).
- [ ] An interface named in the config is still measured.
- [ ] Start check / advisor text says the interface was skipped and how to add it (EN and UK if user-visible).
- [ ] Red test first; CHANGELOG line.
- [ ] Owned files: crates/lw-sense/src/link.rs, crates/lw-sense/src/link/**, crates/lw-run/src/hot_add.rs, tasks/0471-ignore-usb-tether.md, CHANGELOG.md

## How to check

Full CI on the CI host; a fake sysfs table with `usb0` (rndis_host) is skipped, and the same with config listing it is measured.

