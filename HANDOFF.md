# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 4). Merged to local master, NOT pushed: 0281 (compare: no data
for an unmeasured session), 0286+0301 (host and radio events keep their time; RTT above timeout is overrun).
29 commits ahead of origin. CI evidence: local Docker `OFFLINE=1` green (752 tests; `cargo deny` skipped: its
advisory fetch failed). `ak merge --finish` on `runner@sugarlap` was red twice: ssh reset after 1187 s and
1770 s, after the `cargo deny` step; `lab` is not set up for CI (see Needs owner). Cause: network, not code.
Reviews done: tasks 0303, 0304 (range review), 0305 (0286 round 2).

## In flight

Wave 5 (started 2026-12-06 night). Briefs: `.git/briefs/<id>.ak.md`. Base 4adaa70.
| Task | Model | T3 thread |
|---|---|---|
| 0303 DNS same server | opus | task thread "Task 0303 DNS same server" (this wave's coordinator thread has the link) |
| 0236 agreement test | sonnet | task thread "Task 0236 agreement test" |
Push: `ak merge --finish` was red twice (run 1 killed by the 30 min tool limit; run 2 ssh reset after cargo deny, which was green).
Local master is 30 commits ahead of origin. Do not retry more than once more.

## Restart in the new session

Wave 5 starts as a new thread from a once task (see the scheduled task list). It creates its own hourly
watchdog. First step of wave 5: `CI_HOST=runner@sugarlap ak merge --finish` (pushes the 29 commits when green).
If red again with an ssh reset after `cargo deny`: do not retry more than once; keep the local `OFFLINE=1`
Docker run as evidence and tell the owner. Waves done: 4 of 6.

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

1. Push: `CI_HOST=runner@sugarlap ak merge --finish` (see Restart). Run it with no worker running.
2. Wave 5 (2 tasks, no shared files; each a Rust build): 0303 (DNS server per tick, Opus) with 0237 (session
   format version; share `lw-model`, so check) or 0287; 0304 and 0305 touch `link.rs`, `tick/**`, `lw-model`:
   one at a time, after 0303. Then 0300 (Opus), 0236, 0223, 0293, 0291, 0298, 0297, 0294-0296, 0299, 0292.
   0290 (hooks) is p2, risk path. 0302 is blocked by `ak` tasks 0167, 0162.
3. `ak` requests to send: three gates in `ak merge` (empty branch, deleted root test, raised baseline); no false
   "tests 6 -> 0" on a test move; accept backticks in `--brief`; an ssh reset is shown as RED (it is not a test
   result: retry once or say "host lost"). Details: `.git/ak-feedback.md`.
Choices made for the owner tonight (report): one path stays `single_path` until 0300; DNS probe order is
configured, link's systemd servers, global list, no gateway fallback; a gap above 10 s between samples uses
the nominal tick; the agent request on hooks became 0290; remote CI named host, never `auto`;
`ak merge` config set (remote CI, push after green); lefthook installed (privacy, gitleaks, typos, fmt).
Wave 4: 0237 moved to a later wave (shares golden and CONTRACTS with 0286), 0281 took its place; the 0286
worker may edit `ingest.rs`, test files, `demo.rs` and add `not_before` (optional field) to Roam,
Reconnect, ChannelChange; a poll channel change is no AP evidence (follow-up S-A in 0305).

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| `lab` CI: hosts file has no `cpuset=` (lab has isolated CPUs 2,4) | set cpuset; leave | leave | `CI_HOST=lab` fails; only `sugarlap` and local Docker run CI |
| lefthook (task 0305 notes rules-map C12: no new hook until 2026-12-16) | confirm; remove | confirm | delete `tools/install-hooks.sh` after the answer |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0154: `LOCATED_SHARE_MIN` (done) | 1/3; other | 1/3 | higher names the layer less often |
| 0153: host-stall alert key (done) | own; shared | own | shared can hold back an urgent alert |
| `"onFailure": "block"` on the two PreToolUse guard hooks | add; keep | keep | add: a hook timeout blocks every tool call |
| Delete the three `git push --force*` deny rows in `.claude/settings.json` | delete; keep | keep | keep: works with hooks off |

Owner actions (scratch folders, old containers and volumes, one old stash entry): `docs/handoff-history-2026-12.md`.

## Counts

- Returns per branch: wave 4: 0281 once (web must), 0286 once (3 must) and a round 2 with 3 should items.
- Red series: 3 (the third: wave 3 test row of 0289, own cause, fixed). Ratchet exceptions approved: 0.
- Deletion tasks from reviews: 11 (20 items; 5 done). Auto mode: false stops 2 in 8 tasks before this night.

## Rules and traps

- `ak` brief owned list must name test files (for example `compare_tests.rs`): the gate blocks a file outside it. Wave 4 lost one retry.
- `ak merge --finish` pushes by itself; `git push` from a worktree thread is blocked by the guard.
- `cargo deny` needs the network: a lost network shows as a hang, then an ssh reset. `OFFLINE=1 scripts/ci.sh --docker` skips it.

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
