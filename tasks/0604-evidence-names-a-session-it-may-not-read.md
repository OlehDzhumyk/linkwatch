---
id: 0604
title: "CLI texts after 0523: `evidence` and closed sessions, `mark` that merges, `web token` without IPv4"
status: doing
priority: p3
size: s
depends: 0523
branch: t3/task-0604
---

## Why

Review 0523 r1, finding f5 (by reading). Branch t3/task-0523 gives the report commands a clear "permission denied" text. `src/cli/evidence.rs` (lines 34 and 40 to 46) has it only without an argument:
- `evidence <path of a closed session>` says "no session".
- `evidence <id of a closed older session>` reads the id as a bundle key and says "no bundle <id>" of the newest session.

## Done when

- [ ] `evidence` with the path or the id of a session that the user may not read says "permission denied" with the same text as the report commands, exit 1 (`lw_session::access::named` before the key fallback).
- [ ] A bundle key of the newest session still works. An unknown id still says that there is no such session or bundle.
- [ ] A merged `mark` gives exit 0 only when the other mark holds the asked moment (0523 r2 g1). Compare the `at` in the mark id with the request time minus `ago_s`, limit `MARK_MIN_GAP_S`; an id that does not parse claims no mark. Now `src/cli/mark.rs:80` looks only at `ago_s != 0`. Rows: `--ago 1800` then `mark` after 7 s gives exit 1; `--ago 30` two times in 3 s gives exit 0. Correct the comment and `docs/design/canary-mark-and-stats.md` section 1.1.
- [ ] A test row in `crates/lw-sense/src/link.rs`: `br-cafe` is in the address list (0523 r2 g2).
- [ ] The text of `web token` says "No home network IPv4 address found" (0523 r2 g3).

## How to check

Rejects: a closed session gives "no session" or "no bundle". Table test in `src/cli`: path, id, bundle key, unknown id; each for a readable and a closed session.
