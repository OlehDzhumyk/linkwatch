---
id: 0535
title: C1a part 2 follow-ups (review 0516 r2 f2-f6, D19, negative gap_s readers)
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Review 0516 r2 (reviews/2026-12-13-0516-claude-opus-5-5-r2.md) found no must. The worker of 0516a2
left two items open.

## Done when

- [ ] f2: the 0505 r1 f1 row (reset, then host stall) checks the report episode start, not only the live `since` (`crates/lw-run/src/tick/open_run/tests.rs`). A test fails when the live run includes host stall time.
- [ ] f3: CHANGELOG refs for 0483 r1 f1 and f5b are in the right lines.
- [ ] f5: the doc line in `crates/lw-store/src/retention/protect.rs` states that `open_append` continues the file in the same run.
- [ ] f6: the bundle redactor copies `error` only from an allowed list of codes (`crates/lw-store/src/evidence/redact.rs`); an unknown text becomes `other`. A test fails on master.
- [ ] Negative `gap_s`: every reader of a stored `gap_s` clamps or ignores a negative value (lw-core, lw-session); list the readers and their result.
- [ ] D19 (owner decision; analyzer frozen): the reason of an unmeasured IPv4 tick needs a `Sample` field or a host alert kind. Write the options; no code without the owner's yes.
- [ ] Process (f4): the brief template gives a directory glob (for example `writer/**`) when a fix can touch sibling files.

## How to check

Full CI on the CI host.

## Dropped

Merged into 0516 (owner yes, 2026-12-21).
