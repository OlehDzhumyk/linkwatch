# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     `ak handoff check` in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-22 by coordinator thread 12

## 1. State
- master HEAD: f2d58956 — CI: the series end runs after this commit; `origin/master` is the last green commit — last release: v1.1.1
- **PAUSE (owner 2026-12-22): all started work is finished. Start no task, no worker and no lab update until the owner says so.**
- Mode: coordinator plus `delegate_task` workers. The coordinator writes no code. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Models (owner 2026-12-22): Opus 5.6 for workers and reviewers.
- Reviews: neon only. While neon has no quota, an Opus read-only reviewer. At most 3 rounds; back only for a must.
- No tag, release or lab deploy without the owner's word.
- Direction (owner 2026-12-22): first collect all possible data on each platform, then analysis, web UI last.
- Work items: `ak tasks next`, `ak tasks list`. Three tasks have the status `doing` without a worker: 0405, 0599, 0690.

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0600 analyzer reads the new signals (paused at 6c438ec1) | `t3/task-0600-1` | "0600" | after the pause: step 1, then 0656 and 0659, step 3, step 2, step 4 (`.git/handover/report-0654.md`) |

Lab runs a dev build and records. An upgrade starts a new session.

## 3. Next, only after the pause (ordered)
1. Lab update with the collectors 0641, 0648, 0698 (owner allowed it in general; ask again for the day).
2. Collectors (`docs/design/collection-inventory.md`): 0667, 0683, 0684, 0685; then 0642, 0643, 0649, 0650, 0682, 0686-0689. 0677 waits for 0667. Briefs exist for 0667, 0642, 0643, 0649, 0650.
3. 0703 before the writer 0632. 0702 before 0644. 0701 before an analysis reads `adapter_at`.
4. macOS: 0678, 0679 after 0632. CVE: 0705, then 0620 (the owner looks at the UI before the merge), 0621.
5. Home device history 0691-0697, after the answers in section 4.
6. Process text: `.git/handover/todo-process-changes.md`.

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 1 | `docs/design/home-devices.md` D1-D3: off until a yes; own labels and one reverse DNS question; automatic delete after 90 days | no work on 0691-0697 |
| 2 | Release after 1.1.1 | no release |
| 3 | Delete the GitHub branches `t3/task-0612` and `t3/task-0612-red` | keep |
| 4 | Real computers: Windows (0680, 0681), cable (0221), Raspberry Pi and rpm host (0601), phone (0576) | wait |
| 5 | Paid signing certificates (0410, 0411) | none |
| 6 | An older version of this file, in public git history, holds a Wi-Fi network name | leave history; no new names |

## 5. Known traps
- `ak merge` needs a clean main checkout: commit reviews before it starts; do not commit while it runs.
- Before `ak merge` with CI: `set -a; . .git/handover/ci-host.txt; set +a`. Run it with `FULL=1 AK_CI_PASS_ENV=FULL caffeinate -is`.
- Shell variables do not persist between tool calls: write full log paths.
- The report gate reads line 3 as `BRANCH: <name> (head ...)`: no comma after the name.
- Each brief has a `Files you own:` line (backticked paths only) and `Base:`.
- `review.max_rounds = 3`. The spelling hook also checks review files.
- Laptop: about 5 workers, one with local Docker (`lw-target-local`). Use image `rust:1.100.1-bookworm`.
- Owner-only files: `.agent-kit.toml`, `ci/remote.conf`, `ci/Containerfile`, `scripts/ci.sh`, `.github/workflows`.
- Workers: no rebase, merge or cherry-pick step in a brief.
- Held branches, do not merge or delete: `t3/w45-0326-2b-red`, `t3/task-0612-red`, `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0316-f3`, `t3/task-0320`.
- Unmerged, owner decides: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`. `t3/ed7720a7` has uncommitted test edits.

## 6. Pending
- Neon re-review, only if a later change touches these risk paths: 0379 r2, w12-pack, 0383, w12-tests, w13 (Opus reviewed them).
- Last architecture pass: review 14, 7/10, no must (`.git/handover/1-0-arch-review-14.md`); release reviews of 2026-12-10 came later. A new pass is due.
