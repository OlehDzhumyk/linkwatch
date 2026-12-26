---
id: 0859
title: "A finding about the journal is closed before the next release"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

The text is in a private file of the coordinator: `.git/handover/private-2026-12-25-1.md`. It is not in this public repository.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the web-bind journal line is corrected. The journal point of `start_check.rs:174-180` is open; no proof closes the other points.

## Done when

- [ ] Each point of the private file has a correction with a test, or a reason of the owner. The commit text and the changelog say what a user needs, and no more.

## How to check

The private file; the checks of AGENTS.md "Verifying".
