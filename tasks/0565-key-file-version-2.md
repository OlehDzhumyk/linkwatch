---
id: 0565
title: Key file version 2: host, full and view keys
status: done
priority: p1
size: s
depends: 0564
branch: t3/task-0565
---

## Why

Owner decision 3A of task 0564: each full-access device has its own key. The key file must hold more than guests. Spec: `docs/design/home-mode.md` §4. ADR 0021. Same release as 0566 and 0567.

## Done when

- [x] `lw_config::guests` reads versions 1 and 2 and writes version 2. A version 1 entry becomes `view` with an end date of import + 90 days.
- [x] An unknown kind, key or version, a duplicate name, a 5th `host` key or a 37th other key makes the list invalid. The text of the error holds no value of the file.
- [x] A pure function removes a `full` key and the keys that it approved. Keys that the host approved stay.
- [x] `src/cli/wire.rs` carries every field and the kind both ways (`to_web`, `from_web`). Today it drops the kind and writes each entry as `view`. Until 0566 the web layer lets only `view` entries sign in, and a write keeps the others as they are.
- [x] `linkwatch check` reads both versions. No behaviour of the web UI changes yet.

## How to check

Rejects: a version 1 file with `kind = "full"` is accepted, or a version 2 file with an unknown key gives any access, or a revoke of one guest changes a `full` entry of the file to `view`.

Table tests in `guests_tests.rs`: version × kind × key. A round trip through `wire.rs` for each kind.

Model: Opus (credential format).
