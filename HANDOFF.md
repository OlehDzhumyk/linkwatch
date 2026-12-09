# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     .claude/skills/coordinate/handoff-check.sh in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-09 00:50 by coordinator thread 12 (night; owner asleep)

## 1. State
- master HEAD: 0c6d9f0f73af239d7b7fbeaa1d628fed84ffca96 — CI: green at 0c6d9f0f (sugarlap) — on origin since: 2026-12-09 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Lesson 2026-12-08: never put a merge or cherry-pick step in a worker brief (hook + classifier block it); the coordinator merges prerequisites to master first.
- Owner 2026-12-08 (focus shift): finish 0224 and 0414; then focus on all-evidence collection and the person journey from download to daily "internet canary" use. Analyzer scope frozen (layer + blame + inconclusive; no new cause names before 1.0). Design 0417 (Opus) re-plans the queue; owner approves.
- Owner questionnaire 2026-12-08: analyzer frozen; evidence per incident = kernel log + network service journal + raw sample window (no packets); alerts = web UI + ntfy push (no Telegram); summary = canary statistics view per day, week, month (not in alerts; an opt-in push digest at most; owner clarification); person = technical first, ready Pi image after 1.0. Owner correction 2026-12-08: canary = the always-on observation mode (phone / router / internet, when and how long; trusted because the canary is healthy), not an evidence level; levels are basic / diagnose / deep; router access is its own opt-in step (after 1.0 beyond router-audit); Wi-Fi password stays with the OS (0434: hot-add, zero-path start, check step). Design 0417 merged (4 rounds, r1 13 and r2 9 findings closed; tasks 0418-0435). Open owner question: journal access for 0423 (a recommended: systemd-journal group only at level diagnose, template hits only).

## 2. In flight
Plan to 1.0: `.git/handover/plan-1.0.md` (Opus, 2026-12-09): 26 IN tasks, 8 build waves + 1 fix wave + release; owner questions D1-D6 in §4.
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| 0152 batch 2 | - | not started | b1 merged 2aa2f9da; b2 waits: lw-run (0326 2c) and main.rs (0443 s3) are owned | start after 0326 2c and 0443 s3 |
| 0443 step 3 | t3/w49-0443-s3 | w49-0443 (Opus) | done 47ab2551, CI green | Opus review (running), merge; then 0434 |
| 0326 round 2c | t3/w50-0326-2c | w50-0326-2c (Opus) | r1 send-back (task 0454: f1 restart loop, f2-f5, wire.rs line) | review r1 under 0454, local golden + perf B, merge |
| 0437 part A | t3/w52-0437a | w52-0437a (Sonnet) | items 1, 5, 6, 7, 8 (2, 9 after 0326 2c; 3, 4 UI chain) | Opus review, local golden, merge |


Owner waits (2026-12-08 evening):
- Lab: dev .deb of 1f1509ad installed 2026-12-09 00:36 UTC; owner tests sign-in by QR and the first-run card at phone width. `ci-devices.sh check-net runner@lab` not run.
Night heartbeat: scheduled task `linkwatch night heartbeat` (every 2 h, bound to coordinator thread 12, created 2026-12-09 00:38 UTC): delete it when the owner is back.

Held branches (do not merge, do not delete):
- `t3/w45-0326-2b-red` (fecfce4a): red proof of 0326 2b tests; delete after 0326 2b merges (owner or coordinator).
- `t3/w10-0371-design` (7d0eac7): 0371 spec and exhaustive check; merge only after the owner approves the spec.
- `t3/w8-tick` (27fe17b): 0371 rounds 1-3; kept parts listed in the 0371 task file.
- `t3/task-0340-on-base`: old OverrunHold code with open r2 musts; reference only.
- `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` (gate part, `core-tree` gate).
Unmerged, read only (owner decides): `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
Merged but dirty worktree (uncommitted test edits, kept): `t3/ed7720a7`.

## 3. Next (ordered)
Waves W1-W8 and release steps: `.git/handover/plan-1.0.md` §2 and §4. Next after the night wave: W1 = 0443 s3 (chain) + 0326 2c + 0436 after 0326 2b merges.

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
| A7 | CI hosts skipped by `CI_HOST=auto` (lab, fox-lab) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |
| A9 | 4 old stash entries (3 from 0292 gates, 1 scaffold WIP) and `w8ui-0361-red` | drop / keep | keep |
| A10 | Drop-rate bands differ: UI 0.5 and 2 per hour, pack 0.25 and 1 (found in 0347) | one band / keep both | keep both (refactor kept results) |
| D1 | 0326 2b floor RETENTION_MIN_BYTES | keep 320 MiB / 128 MiB | keep 320 MiB (merging with it; reversible) |
| D2 | 0228 IPv6 under the analyzer freeze | full ADR 0012 / collect only / after 1.0 | collect only |
| D3 | 0176 pack asks need incident groups | expose `groups` to pack_rules / key per Episode / after 1.0 | expose `groups` |
| D4 | Spec pack 0451 merged (ADR 0018, evidence-levels.md, canary-mark-and-stats.md, status proposed): 12 questions, list in `.git/handover/review-0452-r2-opus.md` | one questionnaire / per task | all recommended (a) |
| D5 | Release path | skip 0.14.0, go 1.0.0-rc.1 / 0.14.0 first | skip 0.14.0 |
| D6 | Device checks | one lab night with rc.1, Pi memory "not measured" in LIMITS / also a Pi run | lab night only |
| D8 | 0423 step 2 needs sdjournal 0.1.24 (MSRV 1.100.1); CI image is rust 1.100.0 | apply `.git/handover/0423-ci-rust-1.100.1.patch` / own parser (~1000 lines) | apply the patch |
| D9 | One time format in the English UI (task 0453) | 24-hour everywhere / 12-hour everywhere | 24-hour (charts use it) |
| D10 | 0326 2c: a daily summary loads the UTC day only (not day + 1 h before, ADR 0013 D6 rule 2); midnight outage = cut_at_end + cut_at_start | accept / keep +1 h | accept (one clip rule) |
| D7 | Drops proposed by plan | drop 0172, 0283, 0284, 0182; close 0441 / keep | drop and close |

## 5. Known traps (keep short; move stable rules to AGENTS.md)
- `ak merge --finish` needs `set -a; . .git/handover/ci-host.txt; set +a` first; without it CI runs on the Mac and fails (netlink).
- The global `coordinate` skill is the canon text: briefs are in `.git/briefs/` (not `.briefs/`), merge with `ak merge` (not merge-agent.sh), level 1 review is `.claude/agents/branch-reviewer.md` via `Agent` or an Opus `delegate_task`. Worker rules: `.claude/agents/worker.md` (added 2026-12-08).
- A small task (no brief) still needs a `.git/briefs/<id>.md` with a `Files you own:` line for `ak merge`.
- `ak review add` wants `fN: <kind> <CONFIRMED|PLAUSIBLE> <open|closed> <file:line> <text>`; it stops at round 2 (round 3 goes into the r2 file).
- After a rebase, the review gate needs `head` set to the equal commit (check with `git range-diff`).
- Local golden check: per-worktree target (0360), content-based file times (0366).
- `delegate_task` worktrees start from the parent's commit: every brief has `Base:` and the switch line.
- Report gate: exactly `NOT DONE: none`. Tasks gate: no `status: done` while a box is open.
- Owned files in a brief: backticked paths only. `ak privacy` runs inside the worktree.
- Laptop: about 5 workers; only one worker runs local Docker; refactors skip local Docker.
- Owner-only files (`.agent-kit.toml`, CI files incl. `scripts/ci.sh`): a patch in `.git/handover/`.
- Workers: never a rebase, merge or cherry-pick step; never change CI files, not even in temporary commits (lessons 2026-12-08).

## 6. Pending
- gemini-4-neon quota spent 2026-12-08 02:00 (resets about 2026-12-13); Opus reviews go on. review pending: 0379 gemini-4-neon r2 re-check, after 2026-12-13 (Opus did the r2 re-check); w12-pack (r1, r2), 0383, w12-tests, w13 gemini-4-neon r1, after 2026-12-13 if they touch risk paths
- Last architecture pass: review 12, 2026-12-08, 8/10 (`.git/handover/1-0-arch-review-12.md`); merges since: 6 (0380+0375, 0198+0199, 0384+0386+0387, 0385, 0371 spec, 0388+0389); arch review 14 done 7/10, no must (`.git/handover/1-0-arch-review-14.md`; f1 -> 0401, S1+f2,f3,f7 -> 0402, f4,S2-S4 -> 0403, f6 -> 0397); arch review 13 running (d52be8a..b48afe0a383700ece3b1a1bb7f0efb6be06127f3)
- round-1 must report: sent 2026-12-07; since: 0278 r1 0 musts (1 branch)
