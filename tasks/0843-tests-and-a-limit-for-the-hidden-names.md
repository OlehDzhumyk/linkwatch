---
id: 0843
title: "Tests and a journal limit for the hidden names of places"
status: doing
priority: p2
size: s
depends: 0840
branch: t3/task-0843
---

## Why

Review of 0840, round 2. The code is correct in each case that the reviewer ran. But some mutations that show a name of a place to a guest, or open another session, keep all tests green.

## Done when

- [ ] f1: a test fails when the names stay in the episode context, in the message arguments, or in the Markdown export. One test for each.
- [ ] f2: a test fails when the cache does not keep the key and the bare stamps, so an old id opens another session.
- [ ] f3: the journal line with the cause of a 500 has a limit, so many requests of a guest do not fill the journal. A test counts the lines.
- [ ] f4: `docs/LIMITS.md` names the rest after a restart of the service: a bare id can open another session in a rare sequence.
- [ ] f5: `many_names_do_not_make_a_text_slow` fails for a search of each name, and stays stable on a slow CI host.
- [ ] f6: a test for an unknown id of a deleted session, for an id that is made two times, and for the status copy off the async thread. If a row is not possible, drop it with the reason.

## How to check

Each new test is red with its mutation from the review file `reviews/*-0840-*-r2.md`. No answer to the owner changes.

Files you own: `crates/lw-web/src/api/**`, `docs/LIMITS.md`, `tasks/0843-*.md`
