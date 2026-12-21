---
id: 0565
title: Key file version 2: host, full and view keys
status: todo
priority: p1
size: s
depends: 0564
branch:
---

## Why

Owner decision 3A of task 0564: each full-access device has its own key. The key file must hold more than guests. Spec: `docs/design/home-mode.md` §4. ADR 0021.

## Done when

- [ ] `lw_config::guests` reads versions 1 and 2 and writes version 2. A version 1 entry becomes `view` with an end date of import + 90 days.
- [ ] An unknown kind, key or version, a duplicate name, a 5th `host` key or a 37th other key makes the list invalid. The text of the error holds no value of the file.
- [ ] A pure function removes a `full` key and the keys that it approved. Keys that the host approved stay.
- [ ] `linkwatch check` reads both versions. No behaviour of the web UI changes yet.

## How to check

Rejects: a version 1 file with `kind = "full"` is accepted, or a version 2 file with an unknown key gives any access.

Table tests in `guests_tests.rs`: version × kind × key.

Model: Opus (credential format).
