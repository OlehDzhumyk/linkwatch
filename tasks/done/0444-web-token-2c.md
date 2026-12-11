---
id: 0444
title: web token round 2c: UI no-token menu text, locale keys, review r3 f1-f3, token file owner check
status: done
priority: p1
size: s
depends: 0440
branch: t3/w34-0444
---

## Why

Task 0440 round 2b merged in part (t3/w32-0440c, 5476e6f; CI green): the worker could not rebase onto master. A third Opus review of 2b (2026-12-08, verdict merge, 0 must) cannot be recorded as round 3 of 0440 (ak allows two rounds per model), so its findings are here.

## Done when

- [x] UI: menu text by `control.off` (`src/web/ui/src/cards.ts`), as docs/UI-DESIGN.md already says; locale_en.ts and locale_uk.ts keys; rebuilt `dist`.
- [x] r3 f1 (should): `src/cli/web_token.rs:137`: no `[web] listen` and a bad token file: the service listens on 127.0.0.1, but `--new` prints LAN addresses and the QR as "open one of these". When the old and new listen differ: the question says the UI moves to the home network, a restart line, addresses printed as "after the restart". Test row in `a_file_this_version_cannot_read_is_replaced_only_after_yes`.
- [x] r3 f2 (nit): `packaging/deb/postinst:22`, `deploy/install.sh:45`: with a config token, do not advise `--new` (it fails); point to `sudo linkwatch web token`.
- [x] r3 f3 (nit): `crates/lw-web/src/signin_tests.rs:248`: `next` rows for `/%5Cevil`, `%2F%09%2Fevil`, `%2F%0D%0A%2Fevil`.
- [x] f7 (0440 r2): the reader refuses a token file not owned by root (a test switch for normal-user tests).
- [x] CHANGELOG Unreleased (one 0440 entry: extend it); tasks/done/0440 status done.
- [x] Owned files: src/cli/**, src/web/ui/src/**, crates/lw-web/**, crates/lw-config/**, packaging/deb/**, deploy/**, CHANGELOG.md

## How to check

Full CI on the CI host; red rows for f1 and f3 first.
