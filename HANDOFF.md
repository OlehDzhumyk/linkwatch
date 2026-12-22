# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     `ak handoff check` in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-22 by coordinator thread 12

## 1. State
- master HEAD: 9cba8fdc — CI: green at 9cba8fdc — on origin since: 2026-12-22 — last release: v1.1.1
- Mode: coordinator plus `delegate_task` workers. The coordinator writes no code. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Models (owner 2026-12-22): Opus 5.6 for workers and reviewers.
- Reviews: neon only. While neon has no quota, an Opus read-only reviewer (owner 2026-12-21).
- No tag, release or lab deploy without the owner's word.
- Direction (owner 2026-12-21): home mode, then macOS and Windows.
- Work items: `ak tasks next`, `ak tasks list`.

## 2. In flight
| Task | Branch | T3 thread | Next action |
|------|--------|-----------|-------------|
| 0567 web open, host-only full access | `t3/task-0567` | "0567 web open, host-only full access (Opus 5.6)" | security review, then merge |
| CI review and improvement (owner 2026-12-22) | `t3/ci-review` | "CI review and improvement (Opus 5.6)" | read `.git/handover/report-ci-review.md`; owner-only files need the owner before merge |

Lab runs a dev build, not a release. An upgrade starts a new session: ask the owner first.

## 3. Next (ordered)
1. Merge 0567. Tasks 0565, 0566, 0575 and 0567 must release together.
2. Home mode: 0568, 0569, 0570, 0571, 0576, 0572 (show the UI to the owner before merge), 0573; 0574 after 0567.
3. Fix stale task status on master: 0580, 0583 and other merged platform tasks (tick only proven boxes; `ak tasks check`).
4. 0593 (scan trigger keeps the own-trigger time), then the 0405 spec.
5. 0407/0408 (macOS, Windows observers) after the CI stages 0585/0591.
6. 0595: triage the follow-ups moved out of this file.

## 4. Needs owner
| # | Question | Default |
|---|----------|---------|
| 1 | Release after 0567 (1.1.2 or higher) | no release |
| 2 | CI files for 0585, 0591 (platform-seam design, decision 3) | wait; decide with the CI review report |
| 3 | 0582: apply `.git/handover/0406-owner.diff` (.rpm in CI and release) | wait |
| 4 | CVE spec 0282 (`t3/task-0282`, `988b8cf4`): approved in round 6, limit is 3 rounds. Also: N1 gives not-affected when the CNA free text is unreadable; 3 changed API meanings (`.git/handover/report-0282-merge.md`) | not merged |
| 5 | 0404 design decisions 1-2 (pairs of files, not a trait; reword 0404) | the merged code uses the design |
| 6 | Paid signing certificates (0410, 0411) | none |
| 7 | An older version of this file, in public git history, holds a Wi-Fi network name | leave history; no new names |
| 8 | A3: `ak` in GitHub CI needs a token · A9: old stashes, drop or keep · A10: two drop-rate bands | no · keep · keep both |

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
- Held branches, do not merge or delete: `t3/w45-0326-2b-red`, `t3/w10-0371-design`, `t3/w8-tick`, `t3/task-0340-on-base`, `t3/task-0316-f3`, `t3/task-0320`, `t3/task-0282`.
- Unmerged, owner decides: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`. `t3/ed7720a7` has uncommitted test edits.

## 6. Pending
- Neon re-review, only if a later change touches these risk paths: 0379 r2, w12-pack, 0383, w12-tests, w13 (Opus reviewed them).
- Last architecture pass: review 14, 7/10, no must (`.git/handover/1-0-arch-review-14.md`); release reviews of 2026-12-10 came later. A new pass is due.
