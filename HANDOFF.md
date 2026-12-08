# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     .claude/skills/coordinate/handoff-check.sh in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-08 01:30 by coordinator thread 12 (wave 11, night run)

## 1. State
- master HEAD: b39c585eef61fd30555afc2a5ed651ec87e5ffa8 — CI: green at b39c585eef61fd30555afc2a5ed651ec87e5ffa8 (sugarlap) — on origin since: 2026-12-08 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.
- Wave 16 merged 0390 (MIN_MEASURED_SHARE 0.05; r1 f1 owner question: sum over paths or best single path). Wave 15 merged 352b468 (0371 spec + stall_oracle, CI green), 0388 (round 3; r1 f1 and r2 f1 closed by ak review verify; f2 follow-up), 0389, 0391 (CI f2382b7), w14-cleanup 0132+0189+0246 (CI green, head above). Wave 12 merged 0383 (split from w11-live), 0353, 0212 (CI d52be8a), 0380, 0375 (CI 112e01a). Wave 13 merged 0198, 0199 (CI 3df1cc5), 0384, 0386, 0387 (CI aed31f5), 0385 (CI 2e3cb8b); local-k-a snapshot files edited by the coordinator for 0198 (one busy anomaly under 20 % removed). Arch review 12: `.git/handover/1-0-arch-review-12.md` (8/10; routed to 0384-0387, 0297). Local golden check on master (base f2d4921): ok, 968 tests (closes arch 11 f6). Wave 11 merged 0382, 0310, 0309 (CI 92e2009). Wave 10 merged 0381, 0278 (`verify-linkwatch` skill). Arch review 11 and the pre-release quality
  review: `.git/handover/1-0-arch-review-11.md` (findings routed to 0376, 0377, 0379, 0380, 0382, 0383).

- Owner decisions 2026-12-08 (questionnaire): N1 0371 spec approved with the recommended answers (Q1 `Closed`, Q6 delay from the first proof); N3/N4 0379 redo with a per-path open-run API field, new branch from master; N5 0388 one test-only round 3; N6 0383 share-of-time limit in `verdict::limits`; 0222 compare part only (advice in frozen lw-router after 1.0); 0261 the Sessions list reads the report when one exists; format additions allowed: 0297 null availability, 0376 pack readiness field, 0377 dBm text from the API.

- N2 answered by the agent-kit thread 2026-12-08: add `sh scripts/verify-linkwatch.test.sh` to `scripts/ci.sh` step "agent hook and script tests" and to `.github/workflows/ci.yml:94`; not an `ak check` gate (CI container has no `ak`). Also: ci.yml:94 lacks `test-handoff-check.sh` and `test-decision-log.sh`. Task 0389 (brief needs `Gate changes allowed:`).

- Lesson 2026-12-08: never put a merge or cherry-pick step in a worker brief (hook + classifier block it); the coordinator merges prerequisites to master first.

- Queue: 0393 (after 0379), 0394 (after 0371), 0392 (after 0371), 0261+0297, 0376, 0377, 0152, 0312-0314.

## 2. In flight
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| 0222 | t3/w16-0222 (compare part only, owner; advice after 1.0) | w16-0222 (Sonnet) | r1 Opus approve with f1 should (keep measured numbers, mark not ranked) + f2 (reconcile skips not_confirmed): round 2 sent; f3 owner decision | Opus re-check, merge |
| 0379 | t3/w15-0379 (094307f; old held t3/w11-live-on-base: delete when the redo merges) | w15-0379 (Opus) | done; redo review Opus approve (`.git/handover/wave15/0379-opus.md`, f1 -> 0393); old musts closed by verify | blocked: ak has no round 3 and the gate wants a review on the new branch; asked thread Agent-kit (ak-feedback 2026-12-08) |
| 0371 | t3/w15-0371 (6d56abdaef89e55dd7ea026f8c532c3c6c651ea9) | w15-0371 (Opus) | done; CI green, local golden ok, real step P1-P4 0 (small CI, deep local); review Opus approve (`.git/handover/wave15/0371-opus.md`, f1 -> 0394) | blocked: same ak round-3 gap as 0379 |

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
1. Before the v0.14.0 tag: 0379 (held, N3/N4; release blocker); 0297 item 1 (null availability, owner yes);
   `verify-linkwatch`; then 0244 (release candidate on the copied lab session), then 0133 (v0.14.0; deploy with the owner).
2. Next free tasks: few without owner decisions; see ak tasks list (0127, 0132, 0184, 0189, 0199-type leftovers).
3. 0371 implementation after N1. Then 0376, 0377 (owner yes); 0297 (owner yes); 0326 design; 0222 (touches frozen lw-router: owner).
4. RELEASE-1.0 rest: IPv6 0228 (+0224, 0226, 0235); A8 0198, A5 0261, A7 0222, A6 0152, A1 0310;
   C4 0309; S3-S4 (0270, 0278 done); R3-R7; Q2-Q4; release prep (O6).

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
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
- gemini-4-neon quota spent 2026-12-08 02:00 (resets about 2026-12-13); Opus reviews go on. review pending: 0379 gemini-4-neon r2 re-check, after 2026-12-13 (Opus did the r2 re-check); w12-pack (r1, r2), 0383, w12-tests, w13 gemini-4-neon r1, after 2026-12-13 if they touch risk paths
- canon: no CHANGES.md rows after e3848da (checked 2026-12-08)
- Last architecture pass: review 12, 2026-12-08, 8/10 (`.git/handover/1-0-arch-review-12.md`); merges since: 6 (0380+0375, 0198+0199, 0384+0386+0387, 0385, 0371 spec, 0388+0389); arch review 13 running (d52be8a..b48afe0a383700ece3b1a1bb7f0efb6be06127f3)
- round-1 must report: sent 2026-12-07; since: 0278 r1 0 musts (1 branch)
