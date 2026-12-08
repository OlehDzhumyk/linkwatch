# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     .claude/skills/coordinate/handoff-check.sh in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-08 01:30 by coordinator thread 12 (wave 11, night run)

## 1. State
- master HEAD: d52be8a — CI: green at d52be8a (sugarlap) — on origin since: 2026-12-08 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Wave 12 merged 0383 (split from w11-live), 0353, 0212 (CI d52be8a). Wave 11 merged 0382, 0310, 0309 (CI 92e2009). Wave 10 merged 0381, 0278 (`verify-linkwatch` skill). Arch review 11 and the pre-release quality
  review: `.git/handover/1-0-arch-review-11.md` (findings routed to 0376, 0377, 0379, 0380, 0382, 0383).

## 2. In flight
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| 0379 | t3/w11-live-on-base (52f0a6d), held | done | r2 must open | Needs owner N4 |
| 0380+0375 | t3/w12-pack-on-base (5604fc2) | w12-pack 0380+0375 | round 2 reported, CI green, verify-changed ok | fresh Opus r2 re-check; merge; must left -> 0375 Needs owner, merge 0380 alone |
| 0198+0199 | t3/w13-analyze-on-base (base d52be8a) | w13-analyze 0198+0199 (Sonnet) | started 2026-12-08 | Opus review, merge; coordinator runs the local golden check on master |
| 0371 design | t3/w10-0371-design (7d0eac7), worktree kept | done | reported, CI green | owner approves the spec (Needs owner N1); then one implementation worker from master |

Restart in the new session: scheduled task `linkwatch night heartbeat` (every 2 h, bound to coordinator thread 12): delete it in the morning or re-bind it.

Held branches (do not merge, do not delete):
- `t3/w10-0371-design` (7d0eac7): 0371 spec and exhaustive check; merge only after the owner approves the spec.
- `t3/w8-tick` (27fe17b): 0371 rounds 1-3; kept parts listed in the 0371 task file.
- `t3/task-0340-on-base`: old OverrunHold code with open r2 musts; reference only.
- `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` (gate part, `core-tree` gate).
Unmerged, read only (owner decides): `t3/718c924f`, `t3/implement-task-0247`,
`t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
`t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
Merged but dirty worktree (uncommitted test edits, kept): `t3/ed7720a7`.

## 3. Next (ordered)
1. Wave 11, before the v0.14.0 tag: 0379 (Now view open runs; UI; release blocker), 0383 (no linked
   path gets `all_ok_clean`; behaviour change, Opus, local Docker), 0382 (LossWindow default; xs,
   local Docker). Only one local-Docker worker: run 0382 after 0383, or give 0382 no local check.
2. Then on master: the local golden check for 0372, 0176, 0370 (arch review 11 f6), `verify-linkwatch`,
   then 0244 (release candidate on the copied lab session), then 0133 (v0.14.0; deploy with the owner).
3. 0371 implementation after N1. Then 0380, 0376, 0377, 0375; 0353, 0212; 0297 (owner yes); 0326 design.
4. RELEASE-1.0 rest: IPv6 0228 (+0224, 0226, 0235); A8 0198, A5 0261, A7 0222, A6 0152, A1 0310;
   C4 0309; S3-S4 (0270, 0278 done); R3-R7; Q2-Q4; release prep (O6).

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
| N1 | Approve the 0371 spec `docs/design/0371-stall-hold.md` on `t3/w10-0371-design`; its section 9 has 7 questions (main: Q1 no proof after a stall sends nothing vs a marked non-urgent alert; Q6 delay counted from the first proof: C7 19->24, C8 12->14) | approve with the recommended answers / change answers | wait; no 0371 code before a yes |
| N2 | Apply `.git/handover/wave10/ci-verify-linkwatch-test.patch` (one line in owner-only `scripts/ci.sh`: run `verify-linkwatch.test.sh` in CI) | apply / no | not applied; the test runs only by hand |
| N3 | 0379: add a per-path open-run field (with origin) to the live API (ts-rs, format addition) | field / UI rule from existing fields | was: UI rule; after N4 recommended: field |
| N4 | 0379 failed round 2 (a stale report cover hides an outage after our speed test; task file "Rounds 1-2") | redo 0379 with the N3 field (new branch from master) / one more UI round on the held branch | redo with the field |
| A7 | CI hosts skipped by `CI_HOST=auto` (lab, fox-lab) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |
| A8 | Old 15 GB `debug/` folder in volume `lw-target-local` | delete / keep | keep until the owner deletes it |
| A9 | 4 old stash entries (3 from 0292 gates, 1 scaffold WIP) and `w8ui-0361-red` | drop / keep | keep |
| A10 | Drop-rate bands differ: UI 0.5 and 2 per hour, pack 0.25 and 1 (found in 0347) | one band / keep both | keep both (refactor kept results) |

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

## 6. Pending
- gemini-4-neon quota spent 2026-12-08 02:00 (resets about 2026-12-13); Opus reviews go on. review pending: 0379 gemini-4-neon r2 re-check, after 2026-12-13 (Opus did the r2 re-check); w12-pack, 0383, w12-tests gemini-4-neon r1, after 2026-12-13 if they touch risk paths
- canon: no CHANGES.md rows after e3848da (checked 2026-12-08)
- Last architecture pass: review 11, 2026-12-07, 8/10 (`.git/handover/1-0-arch-review-11.md`); merges since: 7 (0381, 0278, 0382, 0310+0309, 0383, 0353+0212): arch review 12 due
- round-1 must report: sent 2026-12-07; since: 0278 r1 0 musts (1 branch)
