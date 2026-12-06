# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 1). Merged, pushed, local full CI green: 0277 (merge
gates, `gates.py`), 0268 (no-data row), 0280 (CVE spec, blocked by review: task 0282), audit of
collector and analyzer (`docs/audit/collector-analyzer-2026-12.md`, tasks 0283-0288).
Lab measurement stopped (owner): no new one until a finished version exists.

## In flight

Wave 2, coordinator thread "t3/night-run-wave-2". Base 551be19.
| Task | Worker thread title | Model | Next action |
|---|---|---|---|
| 0283+0284 | 0283+0284 one-path layer verdicts | Opus | report, review (second family), merge |
| 0288 | merged --no-ci (7abd6c5); waits for `--finish` | Sonnet | `--finish` only when no worker worktree is clean at base (task 0289) |
| review | architecture + quality, 640fa34..551be19 | Opus | file must-fix as tasks |

## Restart in the new session

Watchdog `scheduled-task:525edd0d-0ef7-47e7-92d8-778e057d797a` (wave 2, hourly). Waves done: 1 of 6.

## Night plan (owner, 2026-12-06; this restates all of the night's messages)

Goal: drive toward 1.0 overnight; skip device tests; quality, architecture, speed; resume after a limit.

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
coordinator). No release, tag, deploy, `ssh` or device CI: local Docker only. Skip 0134, 0135, 0244.
Report each choice to the owner.

Run: at most 6 waves, one per thread, next wave by a T3 scheduled task (once). Each wave thread
creates an hourly watchdog bound to itself and deletes it at its end. Architecture and quality
review after 4 merges. Stop: same series red twice, or each next task needs the owner or a device.

## Next (ordered)

1. Opus `architecture-reviewer` + `quality-reviewer` on `2090a30..HEAD` and older unreviewed
   merges (due). Read-only; they may run beside the workers.
2. Wave 2: 0283+0284 (one branch, Opus) and 0288 (Sonnet). Briefs: `.git/briefs/0283.md`,
   `0288.md`: replace `<Base>` with `git rev-parse --short master`. Second-family review for
   0283; `golden-diff-explainer` for each golden diff.
3. Wave 3: 0285, 0286, 0237 then 0287, 0236, 0281, 0223.
4. Then by the Night plan order. 0289 (merge.sh `--finish` removes a running reviewer's
   worktree): do early; until then run `--finish` only when no reviewer is running.
Decisions to report to the owner: one path reuses the layer verdicts with "router not excluded";
intended golden diffs merge after explanation and second-family review.

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| AGENTS rule 2 forbids builds on lab; you allowed device CI on all hosts | add exception; take lab out of `auto` while it records | none written | rule and practice disagree |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0154: `LOCATED_SHARE_MIN` (done) | 1/3; other | 1/3 | higher names the layer less often |
| 0153: host-stall alert key (done) | own; shared | own | shared can hold back an urgent alert |
| Delete the three `git push --force*` deny rows in `.claude/settings.json` | delete; keep | keep | keep: works with hooks off |

Owner actions:
- Delete the scratch folder of the live-data worker (519 MB; path in the report of thread
  "Test the current linkwatch master") and the Docker volume `lw-target-livetest`.
- Remove containers `lw-clip-demo`, `lw-clip-demo2` and old `lw-target-*` volumes (also `lw-target-0267`).
- `git stash list` shows one old entry (not checked here); the two named before are gone.

Small follow-ups: see `docs/handoff-history-2026-12.md` (2026-12-06).
## Counts

- Returns per branch: wave 1: 0277 twice, 0268 none.
- Red series: 1 (wave 1: a docs branch merged without CI failed typos and doc paths; own cause).
- Deletion tasks from reviews: 8 (13 items; 5 done). Ratchet exceptions approved: 0.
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
- Old unmerged branches from before this night, left untouched: `t3/718c924f`,
  `t3/implement-task-0247`.
