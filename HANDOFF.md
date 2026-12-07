# HANDOFF

<!-- Read at the start of every session. Rewrite at the end of each wave, then run
     .claude/skills/coordinate/handoff-check.sh in the main checkout. Sections 1-6: max 80 lines.
     History: docs/process/history/handoff-2026-12.md, task files, CHANGELOG, git. No hand counters. -->

Updated: 2026-12-07 21:10 by coordinator thread 12

## 1. State
- master HEAD: 93c661e — CI: green at c5bc10c (sugarlap; 93c661e is docs only) — on origin since: 2026-12-07 — last release: none
- Goal: linkwatch 1.0 (`docs/RELEASE-1.0.md`). Mode: coordinator plus waves of `delegate_task` workers;
  reviews by Opus, second family (gemini-4-neon) on verdict and risk paths. The lead does not code.
- Work items: `ak tasks next`, `ak tasks list`. Briefs: `.git/briefs/`. Reviews: `reviews/`.

## 2. In flight
| Task | Branch / worktree | T3 thread | Agent status | Next action |
|------|-------------------|-----------|--------------|-------------|
| w8-ui (0269, 0279, 0361, liveLabel test; 0370 blocked) | t3/w8-ui | Stack w8-ui 0269+0279+0361+0370 (Opus) | r1 Opus changes (f1 dBm tie rounding, f2/f3 stale rows); round 2 fixes running, owner agreed; local golden 809 ok at dab3ac7 | short r2 check, merge; 0370 after w8-analyze; 0376, 0377 (owner: format) |
| w8-tick (0371, 0354) | t3/w8-tick | Review w8-tick (neon) | r1 Opus changes (f1: Lapsed delays a real flapping outage); neon running, owner agreed | round 2 after neon; give 0365 file; merge |
| w8-analyze (0372, 0176, 0373) | t3/w8-analyze | Review w8-analyze (Opus), Review w8-analyze (neon) | reported ff720fe (CI green; pack-hashes UK plural, intended); reviews and local golden check running, owner agreed | merge; follow-ups after merges: 0176 S2 (lib.rs, sessions API, main.rs), 0373 f4 (verdict/mod.rs export) |

Restart in the new session: none (no PR watches, no scheduled tasks).

Held branches (do not merge, do not delete):
- `t3/task-0340-on-base`: old OverrunHold code with open r2 musts; reference only.
- `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` (gate part, `core-tree` gate).
Unmerged, read only (owner decides): `t3/718c924f`, `t3/implement-task-0247`,
`t3/implement-task-0283`, `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
`t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
Merged but dirty worktree (uncommitted test edits, kept): `t3/ed7720a7`.

## 3. Next (ordered)
1. Wave 7 (owner 2026-12-07: three Opus stacks; base 93c661e) merged: w7-pack (0369, 0298; 0176 blocked), w7-evidence (0358, 0311; r3 in .git/handover/wave16 only; findings task 0372), w7-alerts (0362, 0363, 0364 code; owner round-3 exceptions for 0358 and 0363). Follow-ups: 0371 (p1, Opus), 0372.
2. Wave 8 (owner 2026-12-07: after arch review 10): briefs in .git/briefs/ w8-ui (0269, 0279, 0361, 0370, liveLabel test), w8-tick (0371, 0354; local-Docker worker), w8-analyze (0372, 0176 with an incident number on Episode, 0373). Then v0.14.0 candidate plus 3-5 days of real recording (0133, 0244). Stash entry `w8ui-0361-red` (d835e35) is applied and committed; dropping it was denied to agents: owner may drop it.
3. Then 0358, 0353, 0212; 0297 needs an owner yes (summary availability null = report format); 0326 design (Opus; ADR first).
4. RELEASE-1.0 rest: IPv6 0228 (+0224, 0226, 0235); A10 0311, A8 0198, A9 0176, A5 0261, A7 0222,
   A6 0152, A1 0310; C4 0309; S1-S4 (0269, 0279, 0270, 0278); R3-R7; Q2-Q4; release prep (O6).

## 4. Needs owner
| # | Question | Options | Default |
|---|----------|---------|---------|
| A7 | CI hosts skipped by `CI_HOST=auto` (lab, fox-lab) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |
| A8 | Old 15 GB `debug/` folder in volume `lw-target-local` | delete / keep | keep until the owner deletes it |
| A9 | 4 old stash entries (3 from 0292 gates, 1 scaffold WIP) | drop / keep | keep |
| A10 | Drop-rate bands differ: UI 0.5 and 2 per hour, pack 0.25 and 1 (found in 0347) | one band / keep both | keep both (refactor kept results) |

## 5. Known traps (keep short; move stable rules to AGENTS.md)
- `ak merge --finish` needs `set -a; . .git/handover/ci-host.txt; set +a` first; without it CI runs on the Mac and fails (netlink).
- `ak review add` stops at round 2. A round 3 (owner exception only) goes into the r2 file; close musts with `ak review verify`.
- After a rebase, the review gate needs `head` set to the equal commit (check with `git range-diff`).
- Local golden check: per-worktree target (0360) and content-based file times (0366). A branch without 0366:
  `git ls-files | xargs touch -c` first, one run at a time. To check another worktree, copy the script into `<wt>/.vc/`.
- `delegate_task` worktrees start from the parent's commit: every brief has `Base:` and the switch line.
- Report gate: exactly `NOT DONE: none`. Tasks gate: no `status: done` while a box is open.
- Owned files in a brief: backticked paths only. `ak privacy` runs inside the worktree.
- Laptop: about 5 workers; only one worker runs local Docker; refactors skip local Docker.
- Owner-only files (`.agent-kit.toml`, CI files): a patch in `.git/handover/`.

## 6. Pending
- review pending: none yet (3 stacks running)
- wave end: read canon CHANGES.md rows newer than `docs/process/canon.md`; port or record each
- Last architecture pass: review 10, 2026-12-07, 8/10 (`.git/handover/1-0-arch-review-10.md`); merges since: 1 (0374)
- round-1 must report: sent 2026-12-07 (3 of 12 branches after rule 14; before: 13 of 19)
