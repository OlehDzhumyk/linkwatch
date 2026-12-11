---
id: 0418
title: README and INSTALL first screen for an internet canary user
status: done
priority: p1
size: s
depends: 
branch: t3/w27-0418
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 1-2, gap G1. Person: technical home user (owner 2026-12-08).
`README.md` starts with badges, router security, CVE and a long feature matrix. The message "is it
me or the internet" is not first. `docs/INSTALL.md` §2 does not say how to find the CPU type.
Model: Sonnet. Kind: docs. Runs in wave A.

## Done when

- [x] README first screen: one sentence (what it answers), one synthetic screenshot of the Now view, 3 install steps, then the details.
- [x] README and INSTALL §2 give `dpkg --print-architecture` and one download line per type.
- [x] INSTALL says how to follow releases (no update check over the network).
- [x] No private data in the screenshot (synthetic UI demo data only).
- [x] Owned files: README.md, docs/INSTALL.md, docs/images/**, CHANGELOG.md, tasks/done/0418-*.md

## How to check

`ak check fast`; a person who does not know the project reads the first screen. Docs only: no code test.
