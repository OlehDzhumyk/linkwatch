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
- [ ] A new signal adds a fixture to the agreement table (`crates/lw-session/src/tests/agreement.rs`).
## How to check
```

| Field | Values |
|---|---|
| `status` | `todo`, `doing`, `blocked`, `done`, `dropped` (`ak tasks move <id> dropped --reason <text>`; the reason goes into `## Dropped`) |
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

The tool is `ak tasks` of agent-kit (a private repository; install the `ak-cli` crate at
rev cc8e37c with `cargo install --git <agent-kit URL> --rev cc8e37c ak-cli --locked`).

- `ak tasks list` shows the open tasks; `ak tasks next` shows the best task to start: the highest
  priority `todo` task whose `depends` are all `done` (`--all` for every ready task).
- `ak tasks move <id> <status>` sets the status; `ak tasks new` writes a task with the next id.
- `ak tasks check` validates the files. `scripts/ci.sh` and the Stop hook (`ak check fast`) run it
  (not GitHub CI: agent-kit is private).

The files are public. Write no personal data, host names or addresses (see `AGENTS.md`).
