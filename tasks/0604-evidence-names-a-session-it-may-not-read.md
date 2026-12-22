---
id: 0604
title: "`evidence` says 'permission denied' for a session that it may not read"
status: todo
priority: p3
size: s
depends: 0523
branch:
---

## Why

Review 0523 r1, finding f5 (by reading). Branch t3/task-0523 gives the report commands a clear "permission denied" text. `src/cli/evidence.rs` (lines 34 and 40 to 46) has it only without an argument:
- `evidence <path of a closed session>` says "no session".
- `evidence <id of a closed older session>` reads the id as a bundle key and says "no bundle <id>" of the newest session.

## Done when

- [ ] `evidence` with the path or the id of a session that the user may not read says "permission denied" with the same text as the report commands, exit 1 (`lw_session::access::named` before the key fallback).
- [ ] A bundle key of the newest session still works. An unknown id still says that there is no such session or bundle.

## How to check

Rejects: a closed session gives "no session" or "no bundle". Table test in `src/cli`: path, id, bundle key, unknown id; each for a readable and a closed session.
