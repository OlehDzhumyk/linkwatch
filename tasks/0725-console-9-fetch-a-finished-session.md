---
id: 0725
title: "Console 9: copy a finished session from a meter"
status: todo
priority: p3
size: m
depends: 0719
branch:
---

## Why

To compare two devices, a person copies a folder by hand today. Decision D3 of the draft: the console copies it when a person asks. With another answer to D3 this task is dropped.
No work before the owner accepts the draft and ends the pause.
Specification: sections 7 and 8, decision D3 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] `sudo linkwatch meters fetch <name>` copies the last finished session to `<data_dir>/meters/<name>/`. `--list` shows the finished sessions. `linkwatch compare` reads the copy.
- [ ] The copy holds only the files of one session, from a fixed list of file kinds. Test: a foreign file, a link and an evidence bundle in the session folder are not sent.
- [ ] The console accepts only plain names from this list. Test: a meter that sends `../x`, an absolute path or a link writes nothing outside the target folder.
- [ ] The bytes are signed in parts, with the number of the part. Test: a changed, a missing and an exchanged part are found, and no half session stays.
- [ ] A break in the copy goes on from the last good part. The copy waits while a load test runs or an outage is open on the meter.
- [ ] The size is known before the start. No space, or above the storage limit: refused before the first byte. The copy counts for the storage limit.
- [ ] The copy never appears as a session of this device: not in the list, the summaries or "usual here".
- [ ] `meters forget <name> --data` deletes the copies. Without `--data` the text says that they stay.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. One run in local Docker with two containers: `fetch`, then `compare` gives the same text as with a folder copied by hand.

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-web/src/link_routes.rs`, `crates/lw-store/src/**` (list of the files, storage limit), `src/cli/meters.rs`, `README.md`, `CHANGELOG.md`, `tasks/0725-*.md`
