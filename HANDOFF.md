# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (night run, end of wave 6, the last). Local master equals origin/master: all pushed.
Wave 6 merged: 0306 (`docs/ANALYSIS-MAP.md`), 0307 (owner removed the agent guard hooks: `guard.sh`,
`guard_git.py`, `guard-edit.sh`, `tools/install-hooks.sh`), 0276 part (`scripts/ui-demo.mjs`: the UI with
synthetic data, no daemon). Push: `CI_HOST=runner@sugarlap ak merge --finish` green (73 s).
Not merged: 0300 (second-family review LOW, 4 must) moved by the owner to the 1.0 lead; 0292 moved to `ak`.

## In flight

- 1.0 lead: T3 thread "linkwatch to 1.0 (Opus lead)", branch `t3/road-to-1-0`. It owns task 0300
  (branch `t3/implement-brief-0300-on-base`, review: `.git/handover/0300-review-round1.md`) and writes
  `docs/RELEASE-1.0.md`. Its rules are in its first message; it works wave by wave with `/coordinate`.
  Its worker branches (`t3/1-0-core-tree-gate`, `t3/1-0-release-publish`, later `t3/1-0-*`) are its own.
- Inputs for it in `.git/handover/`: `ui-critique-neon.md` (UI critique, 17 findings, 8 must),
  `backlog-audit.md` (92 open tasks classified; unverified items marked DOUBT).

## Restart in the new session

No scheduled task. The wave 6 watchdog is deleted. No wave 7 (owner).

## Next (ordered)

1. The 1.0 lead decides the order (`docs/RELEASE-1.0.md`). Its first items: 0300 round 1 (R1-R4, P1);
   UI F01 (green "all OK" during host faults) and F02 (topology blames the ISP on a Wi-Fi fault).
2. `ak` chain 0167 -> 0162 -> 0169 (agent-kit; owner starts it), then delete `.claude/skills/merge-agent`
   (task 0302). `ak clip frames --crop` is merged in agent-kit, not installed. Log: `.git/ak-feedback.md`.
3. Declare `tools/check-*` as `ak check` gates in `.agent-kit.toml` (`[check.gates.<name>] command=[...]`).
4. Follow-ups: `docs/ANALYSIS-MAP.md` DOUBT D1 (0293), D5, D7 can change a verdict; review 0303 item
   (a dead DNS server among working ones is never reported); size baseline entries that shrank.
Choices made for the owner tonight (report): wave 6 took 0292 (no shared files with 0300; 0291, 0293,
0237 overlap); 0174 set done; 0292 blocked, its branch kept as a reference for `ak`; the server half of
0300 R5 (`lw-web`) was a follow-up; tasks 0306 and 0307 created to let `ak merge` take two branches.

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| `lab` CI: hosts file has no `cpuset=` (lab has isolated CPUs 2,4) | set cpuset; leave | leave | `CI_HOST=lab` fails; only `sugarlap` and local Docker run CI |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0154: `LOCATED_SHARE_MIN` (done) | 1/3; other | 1/3 | higher names the layer less often |
| 0153: host-stall alert key (done) | own; shared | own | shared can hold back an urgent alert |
| 0129 vs 0238 (backlog audit: duplicate?) | keep both; close 0129 | keep both | closing 0129 delays histograms until 0237 |
| 0270: owner yes before code, or night rule "UI needs no approval" | ask; no approval | ask | decides who starts 0270 |
| 0282 (CVE spec) priority | p2; p3 | p3 | CVE comes after collector and analyzer |
| `ak` install of the new binary (`--crop`) | install; wait | install | readable screenshots for UI work |

Owner actions: scratch folders, old containers and volumes, stash entries `t0292-gates`, `t0292-gates2`,
`t0292-gates3` (content is in the 0292 branch): `docs/handoff-history-2026-12.md`.

## Counts

- Returns per branch: wave 6: 0300 once (moved to the 1.0 lead). Red series: 0 in wave 6. Ratchet exceptions: 0.
- Deletion tasks from reviews: 11 (20 items; 5 done).

## Pending

- `ak` may read branch `t3/implement-task-0292-on-base` (read-only) for agent-kit 0167 and 0162.
- review pending: 0300 gemini-4-neon, after the round 1 fixes (the 1.0 lead runs it).

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST=runner@sugarlap ak merge --finish` (pushes after green). `ak merge` needs a task id.
- `ak` brief: plain paths, comma separated, no backticks (`.git/briefs/<id>.ak.md`); name test files.
- `--finish` removes the worktrees of the merged branches, also the coordinator's own one.
- No guard hooks since 2026-12-06: the permission classifier, `permissions.deny`, CI and lefthook check.
- `cargo deny` needs the network; a lost ssh after it: retry once, else `OFFLINE=1 scripts/ci.sh --docker`.
- A tool call in the background stops after 30 min: wait with `t3_background_wait`.
- The Mac cannot compile: use CI (Docker or `CI_HOST`). UI pictures: `scripts/ui-demo.mjs` + preview tools.
- `ak clip frames` sheets: 12-13 px text is unreadable; take one PNG per screen state instead.
- Read-only agents have no shell: write the diff to the scratchpad and give them the path.
- Do not run `--finish` while a worker runs; do not commit while `--finish` runs.
- A short hex hash in HANDOFF prose can look like a word to the spelling check: write no hash there.
- Unmerged, left for reading: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283` (replaced by 0300).
