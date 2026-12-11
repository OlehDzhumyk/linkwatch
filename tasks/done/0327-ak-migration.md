---
id: 0327
title: ak migration: replace own check scripts with ak gates
status: done
priority: p0
size: m
depends:
branch: t3/task-0327-ak-migration
---

## Why

Owner, 2026-12-06: "we should have used ak long ago". Each own check script is code to keep and
test; `ak` (agent-kit) has the same checks for every project. Map: agent-kit coordinator message of
2026-12-06 19:28. A new check is an `ak check` gate, never a new script.

`.agent-kit.toml`, `.claude/`, `scripts/ci.sh` and `.github/workflows/ci.yml` are owner-only. Their
part is the patch `.git/handover/ak-migration-owner.patch` (not in the repository).

## Plan (three steps; CI stays green after each)

1. Part 1 (this branch): docs that both the old and the new checks accept (brace paths written
   out, `ak:path-ok` markers next to the old ones); `tools/agent-metrics.py` deleted (ccusage).
2. Owner patch: the ak rules, gates and sets in `.agent-kit.toml`; the file-size baseline in
   `ratchet-baseline.toml`; `scripts/ci.sh` and `ci.yml` call `ak`; the Stop, SubagentStop and
   PreCompact hooks are `ak hook stop` and `ak hook precompact`; the merge-agent skill, the
   trailer hook, `stop-verify.sh` and `precompact-snapshot.sh` are deleted with their test rows.
3. Part 2 (branch `t3/task-0327-part-2`, after the patch is on master): delete
   `scripts/verify-fast.sh`, `tools/check-trailers.py`, `tools/check-doc-paths.py`,
   `tools/ratchetlib.py`, `tools/agent-context-bytes.sh`, `tools/agent-context-budget.json` and
   their tests; `tools/size-ratchet.py` keeps the function part only; the old doc markers go; the
   docs name the ak commands.

## Done when

- [x] Part 1: `ak docpaths` (with the patch config) and `tools/check-doc-paths.py` both pass.
- [x] File-size rule (`max_lines`, limits 500 and 800) gives the same 16 files and sizes as
      `tools/size-baseline.json`; a grown baseline file, a new 501-line file and an 801-line test
      file each fail `ak ratchet check` (checked in a scratch clone with the patch config).
- [x] The owner applied the patch; device CI and GitHub CI green.
- [x] Part 2 merged; no replaced script is left; `ak check fast` and `ak check host` green.
- [x] Owned files: `docs/**`, `tools/**`, `scripts/verify-fast.sh`, `tasks/README.md`, `AGENTS.md`, `HANDOFF.md`, `clippy.toml`, `tasks/done/0327-ak-migration.md`

## Not replaced (and why)

- Long functions stay in `tools/size-ratchet.py` (function part only). An ak `command` rule with
  the clippy parser would run cargo clippy on every `ak ratchet check`, and the Mac host and the
  Stop hook cannot compile (netlink). It also counts long functions per file, not their lines, so
  a long function could grow. Asked of agent-kit in `.git/ak-feedback.md`.
- `scripts/verify-changed.sh` and `tools/check-scenarios.py` stay (owner).
- GitHub CI has no `ak` (agent-kit is a private repository): trailers, doc paths and the context
  budget run in the device CI and `scripts/ci.sh` only, as tasks, privacy and ratchet do since
  0245 and 0257. `ak merge --finish` runs the device CI before every push.

## Weaker or stricter than the old scripts

- Stricter: a pure move of a golden file and a README in a fixture need `Golden-change`; any change
  of `tools/size-baseline.json` needs `Baseline-change` (also a smaller number); a glob in a doc
  must match a file.
- Weaker: `ak trailers` skips merge commits (the old script checked a conflict resolution); `ak
  docpaths` skips a `{a,b}` path (part 1 writes the 5 such paths out) and also paths with
  `> $ ~ , ; = |`; its marker has no reason text (the reason stays as a plain comment).
- Weaker (review round 1): C11, the copy of the local golden outputs, is by hand (`ak merge` does
  not copy); a red `ak merge --finish` does not undo the merges; GitHub CI loses the file-size
  check (no `ak` there); the history files in `docs/process/history/` are not path-checked; the
  Stop hook command exits 127 when `~/.cargo/bin/ak` is missing, so the worker is not held (the
  old hook held it twice). The commit trailer check runs after each Bash call (PostToolUse) and at
  Stop, not only after `git commit`.

## Owner action (review round 1, f1, must)

`ak merge --finish` with a device CI host runs `merge.ci_remote_command` only; the container skips
the host gates. Before or with the patch, the owner sets in the agent-kit project file of linkwatch:
`merge.ci_remote_command = ["sh", "-c", "sh scripts/ci.sh --host-checks && exec sh <agent-kit>/scripts/ci-remote.sh --repo <linkwatch>"]`
(the two paths as in the current value). Then one red device run with a 501-line file must fail.
Without it, tasks, privacy, the ratchets, doc paths, the budget and trailers do not run before a
push (tasks, privacy and the pattern ratchet already did not since the switch to `ak merge`).

## How to check

`ak docpaths`, `ak ratchet check`, `ak check fast`, `ak check host` (with the patch config).

## Result (lead, 2026-12-06, thread 9)

The owner applied the patch. Checked: `ak check fast` ok (8 ok, 2 skip on the Mac), `ak check host` ok
(6 gates), one device CI green (merge of 0304, after `ci-devices.sh on` built the new image), GitHub CI green. The
Owner action above (`merge.ci_remote_command`) stays open as HANDOFF A2 and task 0302.
