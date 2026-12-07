# Handoff

Updated: 2026-12-07 (thread 11). The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/process/history/handoff-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

## State

1.0 lead, thread 11 ended normally. Local master equals origin/master; device CI green.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Mode (owner): coordinator plus waves of `delegate_task` workers (claudeAgent, Opus), reviews by
Opus and the second family (gemini-4-neon); the lead does not code.
Thread 11 merged: 0344, 0293+0131, 0337, 0339 (wave 3); 0345, 0342, 0341 (debt); 0340 lw-core; 0359.
Architecture review 7: `.git/handover/1-0-arch-review-7.md` (8/10, no must). Merges since it: 1 of 4.
Done CODE criteria: R1, R2, R6, A11, C1, C2, C3, A3, A2. In part: C4, A1.

## In flight

- Thread 12 wave 1 (T3 delegates, worktrees from master; briefs in `.git/briefs/`). 0350 merged 2026-12-07 @5850f29 (neon r1-r3, r3 owner exception; owner cap 3.5 ticks).
  - 0343 design (Opus): DONE on `t3/0343-design` @bd57aaa (19 rows, D1-D4, Q1, Q2). Owner 2026-12-07: D1-D4 approved; Q1 as master (stall mark, outage time restarts); Q2 is a follow-up task. Code step: next wave, from `t3/0343-design`.
- Thread 12 wave 2 merged 2026-12-07: 0346, 0329+0355, 0352, 0356 (Opus r1: 0 must; follow-ups in 0361).
- Thread 12 wave 3 (base e890644, 2 workers, laptop limit): 0343 code (Opus; only it runs local Docker), 0338 (Sonnet; gate-file patch to `handover/0338-size-rule.patch`). Owner 2026-12-07: the coordinator applies that patch itself after 0338 reports (config-gate yes for this patch only; second-family review of the gate change before merge). 0338 reported: items 1-3 on `t3/task-0338-on-base` @f519546, CI green. Patch NOT applied: the per-file ak rule is weaker than size-ratchet.py (functions can trade lines; GitHub CI loses the check). Wishes A-C in `.git/ak-feedback.md`; keep size-ratchet.py until ak counts per function. 0343 design merged @81e6e16. New task 0362 (0343 Q2).
  - 0338 items 1-3 MERGED 5fc9ee0, CI green b29d164, pushed (Opus r1 approve; owner allowed config gate (rustfmt comment) and report gate; open items in task file). 0343 code r1 Opus: CHANGES, f1 must (one-path outage + stall: of_tick shows a new layer before d evidence ticks; urgent alert late or lost; regression). f2 -> task 0363 (owner). Neon r1 for 0343 running; then send f1 + neon findings to the 0343 worker (thread `...a9eaf9c6`).
  - 0343 r1 fixes 9bd8d9a..ce81904 (R19-R25; coordinator: R7, R22, R23, rule 9). r2 Opus+neon: CHANGES (weak cap counts own ticks = regression; R20 shows router; ClassOf own; copied rule). Owner 2026-12-07: round 3 as exception, R20 reopened (hold the layer with the mark). Sent back; then r3 Opus+neon, note r3 in the r2 files (ak max 2).
  - 0343 MERGED 28b6239, CI green 707229f, pushed. r3 Opus approve; neon f1 fixed 5948232 (R29), checked by the coordinator. Musts closed with ak review verify (row test exists + fix ancestor). New task 0364 (stall mark in the live verdict). Owner 2026-12-07: back to normal waves (laptop limits stay). Next: wave 4 (0360 Docker, 0347, 0348+0349, 0330, 0351) and arch review 8 (6 merges since review 7).
- Thread 12 wave 4 DONE 2026-12-07: 0360, 0351, 0348+0349, 0330 merged; CI green 8e83a51, pushed. Reviews: Opus r1 all approve; 0330 neon approve. Arch review 8: 7/10 (`.git/handover/1-0-arch-review-8.md`): f1-f3 -> 0365, f4-f6 -> 0357, f8 -> 0347. New tasks 0366 (local checks: same-tree stale build, ci.sh --docker target), 0367 (pack rules left in the pack crate). Wave 5: 0365 first (Opus, neon review), 0347, 0357, 0358, 0361, 0354, 0353, 0297, 0212, 0366, 0367; 0326 design (Opus). After 0365: 0362, 0363, 0364.
- Debt plan, next waves (start each after the merges it needs):
  - Wave 3, after 0346 and 0352 merge: 0347 (UI limits binding), 0348+0349 (pack limits and rules), 0330 (verdict Counts.live; gemini-4-neon review).
  - Wave 4, after 0350 and 0343 code merge: 0351, 0357, 0358, 0353, 0297, 0212. 0354: owner chose the per-interface flag (task file).
- ak 170c5b1 installed 2026-12-07 (agent-kit coordinator; old binary `~/.cargo/bin/ak.prev-8f2de5c`). New: `ak ratchet` command rules, `ak docpaths`/`ak trailers` count lines, `review status --branch`, `ak clean --only volume` (lists only; put task-volume patterns only in `clean.volume_patterns`, never cargo/target caches). `ak merge` config gate and orphan check have gaps until ak 0180. `check-doc-paths.py` is already gone. Next (ak first): 0338 item "function size as `ak ratchet` command rule; delete `tools/size-ratchet.py` and `size-baseline.json`" (CI gate files: `scripts/ci.sh:165,210`, `.github/workflows/ci.yml:84,99`; second-family review).
- ak e2bae94 installed 2026-12-07 (coordinator note 3): guard retired (no effect here); 0178/0179 command-rule fixes. `ak ratchet` still counts per file, so the 0338 size-ratchet.py replacement stays held (wish A in `.git/ak-feedback.md`).
- ak 37d75d66 (coordinator note 4, all feedback items done): `ak ci remote [<commit>]` replaces the ci-host.txt + AK_CI_REMOTE line (tested 3d9b8b0 GREEN, sugarlap 65 s; AGENTS.md updated). Use it in new briefs. Recipe for private golden data: agent-kit docs/recipes.md §5 (candidate task: count gate on local-* cases). New ak feedback: one file, numbered items (`.git/ak-feedback.md`).
- Trap: 0360 gives each worktree its own target, but inside one worktree the build still trusts file times (task 0366): touch the sources and check the test count. To check another worktree, copy the script into `<wt>/.vc/`. Owner may delete the old 15 GB `debug/` folder in `lw-target-local`.
- Held branches (do not merge, do not delete):
  - `t3/task-0340-on-base`: the OverrunHold code of 0343 after two review rounds; open musts in
    `reviews/2026-12-07-0340-*-r2.md` (one a regression). Reference only for 0343.
  - `t3/task-0316-f3` (keep one episode; do not merge); `t3/task-0320` gate part (`core-tree` gate).
- Unmerged, read only: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
  `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.

## Next (ordered; RELEASE-1.0 ids)

1. 0343 OverrunHold (p1, observer rule): design step first. Opus writes a state table of
   OverrunHold with every reviewer sequence of `reviews/2026-12-07-0340-*` as a row; the owner
   approves it; then code (worker, two reviews, second family).
2. 0350 (p1, overrun wall time), 0357 (p1, tick after a long run; with arch review 7 f1-f3, S2).
3. 0346, 0348 (owner: 99.9), 0349, 0347, 0356, 0355, 0353, 0354, 0358.
4. 0338 (architecture review 5 rest; f8, f9 are owner-only files: give a patch).
5. Check the local fixture expectations against the current code before any golden rewrite (owner).
6. 0326 continuous mode with retention (O3; ADR first; Opus). IPv6: 0228 with 0224, 0226, 0235.
7. A10 0311, A8 0198, A9 0176, A5 0261, A7 0222, A6 0152; close 0172; A1 0310.
8. C4 part 2: 0309. S1-S4 (0269, 0279, 0270, 0278) with `.git/handover/ui-critique-neon.md`.
   R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG draft. Arch review 4: 0329, 0330.
9. Last: Q3, Q4, Q2; then prepare the release for the owner (O6: version, notes, rollback step).

## Owner decisions

2026-12-06: F3 lead decides (keep one episode). 0320 gate via ak. 0270 no approval. Local fixtures:
check. 0129 and 0238 keep both. O1 a; O2 b (IPv6 in 1.0); O3 continuous mode (0326); O4 a; O5 a
(replace chrono after 1.0); O6 the lead prepares, the owner releases.
2026-12-07: coordinator and wave mode; 0305 S-B option a. Debt wave before new work. 0348: 99.9.
0340 lw-core part merged with an owner `--no-review` waiver (split after round 2). Worker full CI
runs on the CI host, not in local Docker (AGENTS.md "Verifying").

## Needs owner

| # | Question | Options | Default |
|---|----------|---------|---------|
| A5 | Send `.git/handover/ak-feedback-2026-12-07.md` to the agent-kit coordinator (its thread refuses agent messages) | send / skip | send |
| A7 | CI hosts skipped by `CI_HOST=auto`: lab needs `ci-devices.sh check-net`, fox-lab has no image (`ci-devices.sh on`) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |

Owner actions: drop stash entry "lead-0323-wip-tag" (an agent drop was denied).

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief .git/briefs/<id>.ak.md --report <file> --no-ci`, then
  `CI_HOST="$(sed -n 's/^CI_HOST=//p' .git/handover/ci-host.txt)" ak merge --finish --keep-worktree`.
  The classifier denies `--no-review` and `--no-report` for agents. Report: `STATUS: done (...)`
  (no trailing period) and `NOT DONE: none`.
- Review files: front matter (task, model, round, date, branch, head, status, outcome, fN lines);
  `-> NNNN` right after the place; commit them on master before `ak merge`. At most 2 rounds; ak
  refuses round 3, also for a split branch (only an owner waiver).
- After two rounds with an open must: merge the reviewed part alone or reopen the task; never patch again.
- `ak merge` flags renamed tests; a real rewrite takes `--test-change "<reason, max 200 chars>"`.
- Task files need a `## How to check` section; insert patch text at a line-start header only.
- Briefs: coordinator.md rule 14 (Invariants, Hard cases, SELF-REVIEW; about 25 lines); the reviewer
  gets the same lines. Example: `.git/briefs/0343-design.md`. After 10 branches report round-1 musts.
- `delegate_task` worktrees start from the parent's commit: give `Base:` and the switch line.
- Worker full CI: AGENTS.md "Verifying" (CI host); local Docker only in volume `lw-target-local`.
- Owner-only files (`.agent-kit.toml`, `.claude/`, ci.sh, ci.yml): a patch in `.git/handover/`.
- No `--finish`, no commit while a worker runs. No hex hash here. Task `status`: todo/doing/blocked/done.
