---
id: 0847
title: "Linux Wi-Fi: change of the radio rules, other interfaces of the radio, count of Bluetooth connections"
status: todo
priority: p2
size: m
depends: 0685
branch:
---

## Why

Items V37 to V40 of `docs/design/collection-inventory.md` section 3.4, split from 0685.

## Done when

- [ ] V37: a change of the country rules as cause and kind, without the country. A notice without an interface index is not dropped. A burst has a bound with a count.
- [ ] V38 only on a channel change. V39: count and kind of other interfaces on this radio.
- [ ] V40: count of Bluetooth connections from `/sys/class/bluetooth`. No socket and no address. V40b (bytes) is not in this task: owner decision D3.
- [ ] Each value has three states: value, missing, not read. Each reader works inside the systemd unit, or gives `reader_state` with the reason.
- [ ] One recorded station and survey answer of a real driver, without BSSID and MAC, is a test input for V30 to V36. The capture on a real host needs the yes of the owner; without it, name the gap in `docs/LIMITS.md`.
- [ ] Rest of 0685: the bytes for one day of the station record are measured on a real host (calculated: 4.9 MB before gzip). `docs/LIMITS.md` or the field comments say that a constant signal value can mean "the driver does not measure it", and that only a series can show this.
- [ ] Rest of 0685 (review r1, f4): `docs/LIMITS.md` says that no driver in the kernel fills `ext_busy_ms`, and that `scan_ms` comes only from `iwlwifi` as a radio total that the request of today does not get. Decide if a request for radio statistics is worth it.
- [ ] Rest of 0685 (review r3, f1): on a real driver with transmit offload, check the class counts at the start of an association against `MIN_FRAMES_TO_JUDGE_CLASSES` (1024, from an estimate of 255 frames).
- [ ] From 0685: Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] From 0685: From 0653, own commit: L4 of `docs/design/platform-maximum.md` (section 3), the second signal value, from the same station answer. A constant or absent value is "missing".
- [ ] Collect only: no finding, no verdict, no web UI work, no golden change. A guest sees no new address, name or raw total (test).

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". Hard cases H3 and H4: `.git/briefs/0685.md`.

Files you own: `crates/lw-sense/src/wifi/**`, new `crates/lw-sense/src/bluetooth.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-model/src/**`, `crates/lw-store/src/**`, `crates/lw-web/src/api/**`, `testdata/compat/**`, `src/web/ui/src/api/**`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0847-*.md`
