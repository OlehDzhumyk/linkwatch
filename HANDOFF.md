# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 5). Local master equals origin/master: all pushed.
Wave 5 merged: 0303 (all paths ask one shared DNS server per tick, rotation over servers common to all
links; `ProbeResult.server` recorded; the verdict rule was dropped after review), 0236 (agreement test: live,
load, reclassify). Push: `CI_HOST=runner@sugarlap ak merge --finish` green (84 s; the run before it was red
twice: a 30 min tool limit, then an ssh reset after cargo deny). Reviews: Opus on 0303 (1 must, 3 should,
all fixed in round 1); privacy-auditor clean on both. Waves done: 5 of 6.

## In flight

Wave 6 (started 2026-12-06 night; hourly watchdog bound to the wave 6 coordinator thread):
- 0300, Opus worker, T3 child thread b4853d80 (title "0300 one-path layer verdict"); brief `.git/briefs/0300.md`.
- 0292, Opus worker, T3 child thread (title "0292 merge gate gaps"); brief `.git/briefs/0292.md`.
Branches: see `git branch --list 't3/*'` (worktree branches). Next action: review each branch, merge by `ak merge`.

## Restart in the new session

Wave 6 (the last) starts as a new thread from a once task. It creates its own hourly watchdog and ends
with the morning report for the owner: merged, each choice made for the owner, not done, one recommendation.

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

1. Wave 6 (2 tasks, no shared files, check with grep): 0300 (Opus; one path gets a layer verdict with gateway
   evidence per episode) and 0291 (DHCP sentence hides a live outage) or 0293 (one weak-signal limit).
   Then 0304, 0305 (touch `link.rs`, `tick/**`, `lw-model`: one at a time), 0223, 0298 (after 0300), 0297,
   0294-0296, 0299, 0292, 0237, 0287. 0290 (hooks) is p2, risk path. 0302 is blocked by `ak` tasks 0167, 0162.
2. `ak` requests to send: three gates in `ak merge` (empty branch, deleted root test, raised baseline); no false
   "tests 6 -> 0" on a test move; accept backticks in `--brief`; an ssh reset is shown as RED (it is not a test
   result: say "host lost"); `--test-change` message could name the new tests. Details: `.git/ak-feedback.md`.
3. Follow-up from review 0303 (accepted, no task yet): a dead server among working ones is never reported
   (`DNS_FAILS_TO_COUNT` 2 in a row, one of two servers dead gives AllOk); count failures per server. Size
   baseline: 3 entries shrank and are not locked (`size-ratchet update` needs a clippy JSON from Docker).
Choices made for the owner tonight (report): one path stays `single_path` until 0300; DNS probe order is
configured, link's systemd servers, global list, no gateway fallback; a gap above 10 s between samples uses
the nominal tick; the agent request on hooks became 0290; remote CI named host, never `auto`; `ak merge` config
set (remote CI, push after green); lefthook installed. Wave 5: the DNS server is stored in `Sample.dns.server`
(inside `ProbeResult`, not top level, to avoid 4 `lw-session` files); no new verdict value; 0303 merged with a
`--test-change` waiver for one removed test (rule changed on purpose); the different-server verdict rule was
removed (it fired only on stale data); known limit: paths on different networks share no server.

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

- Returns per branch: wave 5: 0303 once (1 must, 3 should). Red series: 3. Ratchet exceptions approved: 0.
- Deletion tasks from reviews: 11 (20 items; 5 done).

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
