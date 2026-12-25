---
id: 0691
title: "The device history file: spans, limits, delete, hiding, automatic delete"
status: todo
priority: p2
size: l
depends: 0690
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 3.5, 6, 7 and 9. This task has the file and its rules only: nothing records and nothing reads it yet.

## Done when

- [ ] `lw-store` `device_history`: the format of section 7, 0600 from the first byte, temporary file and lock. A missing value is an absent field.
- [ ] Only the module can write the file. The raw types are not in `lw-model`. `Debug` and error texts have no value: test `debug_and_errors_hide_the_device_history`.
- [ ] Delete one (also "do not store it again"), one network, all. A test searches the bytes of the whole directory for the old values, also after a write that failed, and with an old temporary file.
- [ ] Hiding replaces a month of raw data in one step; the ids and the times stay; the same byte search. A crash test before and after the rename.
- [ ] Automatic delete with the two ages of section 6.2. A table test: clock back, clock forward by a year and corrected in 24 h, never synchronized, service off for a long time, an entry from the future, a laptop that runs 8 h a day.
- [ ] Sightings wait 90 s, and the generation drops them: a table test with network change, off, delete and hide in the wait.
- [ ] Limits of section 7, each a constant with a reason. A device with a label goes last. The list knows how many went.
- [ ] Bad file, newer version, full disk: the states of sections 6 and 7.2. A test opens a data folder with the file through `sessions()` and the retention pass: both ignore it, and the file stays.
- [ ] Test `an_evidence_bundle_has_no_device_history`.
- [ ] The size of 30 devices, 90 days, 6 spans per day is measured and written into section 7.1.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file and no `testdata/compat/session-fields.txt` change.

Files you own: new `crates/lw-store/src/device_history.rs`, new `crates/lw-store/src/device_history/**`, `crates/lw-store/src/lib.rs`, `crates/lw-store/src/limits.rs`, `crates/lw-store/Cargo.toml`, `Cargo.lock`, `docs/design/home-devices.md` (section 7.1), `CHANGELOG.md`, `tasks/0691-*.md`
