---
id: 0759
title: "The package installs the documents that the program names; two wrong labels"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Found by the check of the user documents (2026-12-23).

## Done when

- [ ] Each document that a message of the program names is in the `.deb` and the `.rpm`, or the message gives the web address. Today INSTALL, LIMITS and ADVISOR are not installed, and links in the installed README and FEATURES break. `check-deb.sh` and `check-rpm.sh` test it.
- [ ] `Documentation=` of `deploy/linkwatch.service` names a file that `deploy/install.sh` installs.
- [ ] The label `sys.adapter_snmp` says "SNMP v2c" in both languages: the client has no v1. `dist` is built again.

## How to check

The two package checks in full CI, red without the change.

Files you own: `packaging/**`, `deploy/**`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0759-*.md`
