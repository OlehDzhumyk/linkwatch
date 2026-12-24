---
id: 0820
title: "Export of a session for an AI or another tool: all raw values, private names masked, the fields explained"
status: todo
priority: p3
size: m
depends: 0751
branch:
---

## Why

**Postponed by the owner on 2026-12-23, all steps, until the collectors are done.** Step 1 exists as a proposal: [ai-export.md](../docs/design/ai-export.md). Its decisions are open.

Owner, 2026-12-23: the raw data must be useful also when the analyzer is weak, for example for an AI that reads it later. The records are there (`samples`, `wifi`, `events`, `host`, `speed`, JSON lines). Three things are absent: private values are open in these files, no file explains the fields and units, and a long session is too large for one conversation.

## Done when

- [ ] Step 1, a specification in `docs/design/` and the yes of the owner: a new format needs it. It decides the command, the files, the size steps and the masking.
- [ ] One command writes one archive from a stored session: the raw records of a chosen time, a summary for each minute and hour, the list of outages with the raw seconds around each one, and a description of each field with its unit and the meaning of "absent".
- [ ] The masking is the allow-list of the evidence bundle (`crates/lw-store/src/evidence/redact.rs`), used again and not copied. A field without a rule does not go out. The same device or network keeps one name in the whole archive.
- [ ] The conclusions of linkwatch are in a separate file with the version that made them, so a reader can work without them.
- [ ] The archive says what was not measured: gaps, readers that did not run, values that this platform does not have.
- [ ] Nothing is sent anywhere. The command writes a file, and the text says what a person gives away with it.
- [ ] The description of the fields comes from the code or a test compares it with the code, so a new collector cannot forget it.

## How to check

A test with invented private values finds none of them in the archive. A test for each record kind. The checks of AGENTS.md "Verifying".

Files you own: `docs/design/**` for step 1; the specification names the files of step 2.
