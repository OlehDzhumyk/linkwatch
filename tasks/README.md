# Tasks

The project work is stored here, so it survives a lost session. One file is one task:
`tasks/NNNN-slug.md`. `NNNN` is the id, four digits. The slug is lower case with hyphens.

## File format

```
---
id: 0100
title: Short title
status: todo
priority: p1
size: s
depends: 0090, 0091
branch:
---

## Why
## Done when
- [ ] One check per line. Each line can pass or fail.
## How to check
```

| Field | Values |
|---|---|
| `status` | `todo`, `doing`, `blocked`, `done` |
| `priority` | `p0` (first) to `p3` (last) |
| `size` | `xs`, `s`, `m`, `l` |
| `depends` | ids that must be `done` first, separated by commas; empty if none |
| `branch` | the git branch that holds the work; empty until work starts |

A `done` task has all its "Done when" boxes checked.

## Rules

1. An agent sets `status` and `branch` in its own branch. The coordinator merges the branch.
2. Do not edit a task that another branch changes.
3. A done task stays in `tasks/` until the next release. Then move it to `tasks/done/`.
4. A new task takes the next free id.

## Tool

- `tools/tasks.py list [--status S]` shows the tasks.
- `tools/tasks.py next` shows the best task to start: the highest priority `todo` task
  whose `depends` are all `done`.
- `tools/tasks.py check` validates the files. CI runs it.
- `python3 tools/test_tasks.py` runs the self-test.

The files are public. Write no personal data, host names or addresses (see `AGENTS.md`).
