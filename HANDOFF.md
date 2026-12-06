# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 2). Merged: 0288 (small collector inputs). Not merged:
0283+0284 (blocked, replaced by 0300; branch `t3/implement-task-0283` stays for reading). Opus review 7
(640fa34..551be19) is done: tasks 0291-0299. Pushed after a green `--finish` (two earlier runs failed
on a typo in this file; own cause). Later HANDOFF commits are local; the push guard stopped the push.
Lab measurement stopped (owner): no new one until a finished version exists.

## In flight

Wave 3 (started 2026-12-06 night): 0285 (Opus, brief `.git/briefs/0285.md`, thread 'Task 0285 overrun on stalled tick') and
0289 (Sonnet, small, no brief, thread 'Task 0289 finish keeps running worktrees'). Branch names: see `git worktree list`.
Watchdog task `scheduled-task:024456cc-25d1-4b33-91ff-231773a1b771` (hourly, bound to the wave 3 thread).

## Restart in the new session

Create the hourly watchdog bound to the new thread (see "Run"). Waves done: 2 of 6. Wave 2 watchdog
is deleted. Master CI is green and pushed to the last merge. The wave 3 task is scheduled once (04:19 UTC).

## Night plan (owner, 2026-12-06; this restates all of the night's messages)

Goal: drive toward 1.0 overnight; no live-product tests on devices (CI may and must run, also on other hosts: sugarlap, fox-lab, lab; faster); quality, architecture, speed; resume after a limit.

Priority 0 (owner, 2026-12-06): use `ak` in place of own repo scripts and checks. Missing or wrong in `ak`:
ask the `ak` orchestrator (thread "Agent-kit"); if it helps more than one project, you MUST ask; if not, write it here.
Never write a shell-command parser: use settings permissions (memory: no-command-parser).
Priority order (nothing is dropped; later items start when collection and analysis are trusted,
i.e. the audit's must-fix findings are closed):
1. Collector quality: audit, its fixes, 0235, 0237, 0219-0221, 0223-0231.
2. Analyzer quality: audit fixes, 0281, 0172, 0236, 0222, 0241 (perf).
3. Screens and release preparation: 0269, 0279, 0265, 0243, 0278.
4. CVE analyzer (spec merged: `docs/CVE-ANALYZER.md`; review blocked it: no CVE code before task
   0282), then a proper apartment editor (ROADMAP §1).
5. Rest of `docs/ROADMAP.md`.
Stay on this course (owner agreed, 2026-12-06): no lower item while a higher one has ready work.

Product constraint (owner): there is no long cable here, and many users have none. **Wi-Fi only
(one path) is a first-class case:** each conclusion must be useful and honest without Ethernet.
Memory (0238) is later: the measuring computer has enough resources.

Rules: UI changes, specs, CLI flags and API fields need no owner approval; merge after review;
mockup + screenshots for UI; second-family review on risk paths; stored formats change only by
adding. A generally useful tool may be requested from `ak` (log in `.git/ak-feedback.md`, send to its
coordinator). No release, tag or deploy. CI may run on other hosts (CI_HOST); no device tests of the live product. Skip 0134, 0135, 0244.
Report each choice to the owner.

Run: at most 6 waves, one per thread, next wave by a T3 scheduled task (once). Each wave thread
creates an hourly watchdog bound to itself and deletes it at its end. Architecture and quality
review after 4 merges. Stop: same series red twice, or each next task needs the owner or a device.

## Next (ordered)

1. Nothing is left to finish: 0288 is merged. Push the last HANDOFF commits if the guard allows it.
2. Wave 3 (2-3 tasks, no shared files): 0285 (F3, Opus; owns tick.rs and ingest.rs) and 0289 (Sonnet,
   shell only). 0286 shares `tick.rs` with 0285: next wave. 0293 and 0291 may join if their files do
   not meet 0285's (check the "Owned files" lines).
3. Then in order: 0286, 0237, 0287, 0300 (one-path layer with gateway evidence; Opus; needs 0285
   merged: same `ingest.rs`), 0236, 0281, 0223, 0293, 0291, 0298, 0297, then 0294-0296, 0299, 0292.
   0290 (hooks, handbook findings) is p2: small, risk path, second-family review.
4. Then by the Night plan order. After 4 more merges: architecture and quality review (Opus).
Choices made for the owner tonight (report): one path stays `single_path` until 0300 (a tick
state does not prove a gateway reply for a whole episode); DNS probe order is configured, link's
systemd servers, global list, no gateway fallback; a gap above 10 s between samples uses the nominal
tick (my value); the agent request on hooks became 0290 (`onFailure` waits for the owner).

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| AGENTS rule 2 forbids builds on lab; you allowed device CI on all hosts | add exception; take lab out of `auto` while it records | none written | rule and practice disagree |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0154: `LOCATED_SHARE_MIN` (done) | 1/3; other | 1/3 | higher names the layer less often |
| 0153: host-stall alert key (done) | own; shared | own | shared can hold back an urgent alert |
| Add `"onFailure": "block"` to the two PreToolUse guard hooks (an agent asked; needs Claude Code 2.1.295+) | add; keep | keep | add: a hook timeout blocks, a wrong effect could block every tool call |
| Delete the three `git push --force*` deny rows in `.claude/settings.json` | delete; keep | keep | keep: works with hooks off |

Owner actions (scratch folders, old containers and volumes, one old stash entry): `docs/handoff-history-2026-12.md`, 2026-12-06 night.
Small follow-ups: see `docs/handoff-history-2026-12.md` (2026-12-06).
## Counts

- Returns per branch: wave 1: 0277 twice, 0268 none. Wave 2: 0288 once, 0283 twice (then dropped).
- Red series: 2 (wave 1: a docs branch merged without CI failed typos and doc paths; wave 2: a commit hash in HANDOFF failed typos; both own cause).
- Deletion tasks from reviews: 11 (20 items; 5 done). Ratchet exceptions approved: 0.
- Auto mode: false stops 2 in 8 tasks before this night.

## Rules and traps

- Rules: `AGENTS.md`, `docs/process/coordinator.md` (no deploy without the owner).
- No process freeze (owner, 2026-12-06).
- `gemini-4-neon` only for cross-model work, until 2027-01-02.
- The Mac cannot compile: use Docker CI. Do not build on `ssh lab`.
- Device CI: each host needs the image of the current `ci/Containerfile`.
- After a compaction read `.git/handoff-snapshot.md`. `ak` feedback log: `.git/ak-feedback.md`.
- Merge with `/merge-agent` and `--owns .git/briefs/<id>.md`.
- Guards stay repo scripts (`guard.sh`, `guard-edit.sh`, `merge.sh`); no `ak guard` (2026-12-05).
- The guard blocks `git stash drop` and other commands that throw away work.
- Docs-only branch: run `python3 tools/check-doc-paths.py check` and typos before the merge.
- `.claude/` is in the global gitignore: new files there need `git add -f`.
- Split `analyze/tests/trust_masking_episodes.rs` and `lw-support-report/src/tests.rs` before
  the next row, if still large. `build_pack` must shrink when touched.
- A short hex hash in HANDOFF prose can look like a word to the spelling check: write no hash there.
- Old unmerged branches from before this night, left untouched: `t3/718c924f`,
  `t3/implement-task-0247`.
