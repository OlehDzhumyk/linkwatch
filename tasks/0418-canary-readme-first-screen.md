---
id: 0418
title: README and INSTALL first screen for an internet canary user
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 1-2, gap G1.
`README.md` starts with badges, router security, CVE and a long feature matrix. A person who wants
to know "is it me or the internet" does not see that message first. `docs/INSTALL.md` §2 does not
say how to find the CPU type. Model: Sonnet. Kind: docs.

## Done when

- [ ] README first screen: one sentence (what it answers), one synthetic screenshot of the Now view, 3 install steps, then the details.
- [ ] README and INSTALL §2 give `dpkg --print-architecture` and one download line per type.
- [ ] INSTALL says how to follow releases (no update check over the network).
- [ ] No private data in the screenshot (synthetic UI demo data only).
- [ ] Owned files: README.md, docs/INSTALL.md, docs/images/**, CHANGELOG.md, tasks/0418-*.md

## How to check

`ak check fast`; a person who does not know the project reads the first screen.
