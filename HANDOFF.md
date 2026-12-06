# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 3). Merged and pushed: 0288, 0289, 0285, and a fix of
`merge.test.sh` (the test repo read the user's git ignore file). Full CI is green on `runner@sugarlap` (83 s).
Four merges since the Opus review 7: an architecture and quality review is due (one pass, see Next).
Lab measurement stopped (owner); lab may run CI (AGENTS rule 2 changed, owner 2026-12-06).

## In flight

Wave 4 (briefs in .git/briefs): 0286+0301 (Opus, thread b4853d80 child e24c990b), 0281 (Sonnet, child 77b0bbf0).
Watchdog: scheduled-task fda4e1c3 (hourly). 0237 waits: it shares golden and CONTRACTS with 0286.
Review pass (range since review 7) still to run after both workers report.

## Restart in the new session

Wave 3 watchdog is deleted. Wave 4 starts as a new thread from a once scheduled task (see the
scheduled task list: `scheduled-task:edf1c6f9-6114-4b41-8247-1f66a6dd369b`, 06:32 UTC). Three HANDOFF commits are not pushed. The wave 4 thread creates its own hourly watchdog. Waves done: 3 of 6.

## Night plan (owner, 2026-12-06; this restates all of the night's messages)

Goal: drive toward 1.0 overnight. No tests of the live product on devices; CI may and must run, also on
other hosts (`CI_HOST=runner@sugarlap`, fox-lab, lab): faster. Quality, architecture, speed; resume after a limit.
Priority 0: use `ak` in place of own scripts. A gap or fault in `ak`: ask the `ak` orchestrator (thread
"Agent-kit"); if it helps more than one project you MUST ask; if not, write it here. No own shell-command
parser: use settings permissions. Coordinator may change the `ak` project file and decide `ak` matters.
Priority order (later items start when collection and analysis are trusted):
1. Collector quality: audit fixes, 0235, 0237, 0219-0221, 0223-0231.
2. Analyzer quality: audit fixes, 0281, 0172, 0236, 0222, 0241 (perf).
3. Screens and release preparation: 0269, 0279, 0265, 0243, 0278.
4. CVE analyzer (no CVE code before task 0282), then a proper apartment editor.
5. Rest of `docs/ROADMAP.md`.
Product: Wi-Fi only (one path) is first class. Not everyone has Ethernet: from each condition squeeze
the honest maximum the data allows; name what is unknown.
Rules: UI changes, specs, CLI flags and API fields need no owner approval; merge after review; mockup +
screenshots for UI; second-family review on risk paths; stored formats change only by adding. No release,
tag or deploy. Skip 0134, 0135, 0244. Report each choice to the owner.
Review (owner): one reviewer per wave, two if needed, after all workers report; findings go back to workers.
Run: at most 6 waves, one per thread, next wave by a once task. Stop: same series red twice, or each next
task needs the owner or a device.

## Next (ordered)

1. Wave 4 start: one review pass on the range since review 7 (architecture-reviewer and quality-reviewer,
   Opus, read-only: save the diff to a file for them; they have no shell). Its deletion tasks go to the top.
2. Tasks: 0286 and 0301 together (one worker, both own `tick.rs`; Opus), 0237, 0287, 0300 (Opus; same
   `ingest.rs` as 0285, merged now), 0236, 0281, 0223, 0293, 0291, 0298, 0297, then 0294-0296, 0299, 0292.
   0290 (hooks) is p2, risk path, second-family review. 0302 (remove merge.sh) is blocked by `ak` tasks 0167, 0162.
3. `ak` requests to send: three gates in `ak merge` (empty branch, deleted root test, raised baseline); no false
   "tests 6 -> 0" on a test move; accept backticks in `--brief`. Details: `.git/ak-feedback.md`.
Choices made for the owner tonight (report): one path stays `single_path` until 0300; DNS probe order is
configured, link's systemd servers, global list, no gateway fallback; a gap above 10 s between samples uses
the nominal tick; the agent request on hooks became 0290; remote CI named host, never `auto`;
`ak merge` config set (remote CI, push after green); lefthook installed (privacy, gitleaks, typos, fmt).

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0154: `LOCATED_SHARE_MIN` (done) | 1/3; other | 1/3 | higher names the layer less often |
| 0153: host-stall alert key (done) | own; shared | own | shared can hold back an urgent alert |
| `"onFailure": "block"` on the two PreToolUse guard hooks | add; keep | keep | add: a hook timeout blocks every tool call |
| Delete the three `git push --force*` deny rows in `.claude/settings.json` | delete; keep | keep | keep: works with hooks off |

Owner actions (scratch folders, old containers and volumes, one old stash entry): `docs/handoff-history-2026-12.md`.

## Counts

- Returns per branch: wave 3: 0289 once (review must), 0285 none.
- Red series: 3 (the third: wave 3 test row of 0289, own cause, fixed). Ratchet exceptions approved: 0.
- Deletion tasks from reviews: 11 (20 items; 5 done). Auto mode: false stops 2 in 8 tasks before this night.

## Rules and traps

- Rules: `AGENTS.md`, `docs/process/coordinator.md` (no deploy without the owner).
- `gemini-4-neon` only for cross-model work, until 2027-01-02.
- The Mac cannot compile: use CI (Docker or `CI_HOST`). Merge: `ak merge <branch> --task <id> --brief <plain
  brief> --no-report/--no-review "<reason>" --no-ci`, then `CI_HOST=runner@sugarlap ak merge --finish`.
- `ak` brief: plain paths, comma separated, no backticks (files `.git/briefs/<id>.ak.md`). `merge.sh` stays a fallback.
- `.claude/agents/worker.md` does not exist: the brief alone must be enough for a worker.
- Read-only agents have no shell: write the diff to the scratchpad and give them the path.
- A test that makes a scratch git repo must ignore the user's git ignore file (`XDG_CONFIG_HOME`).
- Do not run `--finish` while a worker runs; do not commit while `--finish` runs.
- After a compaction read `.git/handoff-snapshot.md`. `ak` feedback log: `.git/ak-feedback.md`.
- The guard blocks `git stash drop` and other commands that throw away work. No `ak guard` (2026-12-05).
- Docs-only branch: run `python3 tools/check-doc-paths.py check` and typos before the merge.
- `.claude/` is in the global gitignore: new files there need `git add -f`.
- Split `analyze/tests/trust_masking_episodes.rs` and `lw-support-report/src/tests.rs` before the next row,
  if still large. `build_pack` must shrink when touched.
- A short hex hash in HANDOFF prose can look like a word to the spelling check: write no hash there.
- Unmerged branches, left untouched: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283` (blocked, replaced by 0300; for reading).
