# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-12-06 (night run; check `git log` for later work).
- 0260, 0240, 0217 are merged and pushed. GitHub CI of that series was green (441caf9).
- 0192 is done. The lab measurement is stopped and disabled (owner): no new measurement
  until a finished version exists.

## In flight

Wave 1. Done: 0268 and 0280 merged and pushed; audit merged locally (`docs/audit/`, tasks 0283-0288).

| Task | T3 thread (delegate id suffix) | Next action |
|---|---|---|
| 0277 merge gate (Opus) | night-w1-0277, run 2 (review round 1 of 2) | fresh neon + Opus re-check, merge, `--finish` |

Wave 2 (briefs ready in `.git/briefs/`, set `Base:` first): 0283+0284 (Opus), 0288 (Sonnet).
Wave 3: 0285, 0286, 0237 then 0287, 0236, 0281, 0223.
Decisions for the owner's report: one path reuses the layer verdicts with "router not excluded";
golden diffs of intended behaviour merge after `golden-diff-explainer` and a second-family review.

## Night plan (owner, 2026-12-06; this restates all of the night's messages)

Goal: drive toward 1.0 while the owner sleeps. Skip what needs a real device. Work is productive and
of good quality; keep architecture and speed. Continue after a usage limit.

Priority order (nothing is dropped; later items start when collection and analysis are trusted,
i.e. the audit's must-fix findings are closed):
1. Collector quality: audit, its fixes, 0235, 0237, 0219-0221, 0223-0231.
2. Analyzer quality: audit fixes, 0281, 0172, 0236, 0222, 0241 (perf).
3. Screens and release preparation: 0269, 0279, 0265, 0243, 0278.
4. CVE analyzer (spec merged: `docs/CVE-ANALYZER.md`; review blocked it: no CVE code before task
   0282), then a proper apartment editor (ROADMAP §1).
Stay on this course (owner agreed, 2026-12-06): do not start a lower item to fill a free slot while
a higher item has ready work.
5. Rest of `docs/ROADMAP.md`.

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

During the night run the "Night plan" order above wins over this list.

1. 0277 (merge.sh gate cases; Opus, neon), then 0265, alone, with a tried rollback step (owner, 2026-12-06). Do not start
   `release.yml` by hand before it is done.
2. 0268 (p1: the support pack states "0.00 % (Poor)" with no data), then 0269 (in 0.14.0; UI task).
3. Release path: 0241 (perf; brief ready, run it alone), 0243, 0278, 0244, then 0133 (0.14.0).
4. Follow-ups: 0275, 0273, 0274, 0276 (after 0265), 0262-0264, 0266, 0270 (spec first), 0271.
5. Preparation: 0235 (IpAddr, before 0224, 0226, 0228), 0236, 0237, 0238, 0239.
6. Diagnostics 0219-0228 in id order; 0229-0234 after the release.
7. Last: 0184 and 0216 (they touch most files).
- After 0277: protect gate files (CI, hooks, `merge.sh`); owner, 2026-12-06. Until then
  the coordinator checks by hand why a branch changes them.
- Owner (2026-12-03): product work only, at most 3 workers.
- Post-release candidates: a reopen may miss the `seq` of a file that an old compression
  removes (0259); no test that the web task ends on stop (0242). Parked until `ak`: 0182, 0183,
  0190, 0206. Deferred to 1.0: 0166, 0180.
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

Small follow-ups: `support_report::build_pack` has its own never-had-link test: use
`IfaceReport::never_had_link()` when the function is split. A deploy without a terminal must keep
the old packaged config (`compress_old`, 0218): add to the deploy recipe (0243). Fix the
`seed_hop` comments with the next `lw-core` change (0205).

## Counts

- Returns per branch: 3 (wave of 2026-12-05: 0260, 0217, 0240, once each).
- Red series: 0 (one merge CI red once, own cause).
- Deletion tasks from reviews: 8 (13 items; 5 done). Ratchet exceptions approved: 0.
- Merges since review 6: 4 at the last count (0248, 0251, 0252, 0257), then more waves.
  An Opus review pass is due (coordinator rule 5): count first.
- Auto mode: false stops 2 in 8 tasks (above 1 per 10; reported to the owner).

## Rules and traps

- Rules: `AGENTS.md`, `docs/process/coordinator.md` (no deploy without the owner).
- No process freeze (owner, 2026-12-06).
- `gemini-4-neon` only for cross-model work, until 2027-01-02.
- The Mac cannot compile: use Docker CI. Do not build on `ssh lab`.
- Device CI: each host needs the image of the current `ci/Containerfile`.
- After a compaction read `.git/handoff-snapshot.md`. `ak` feedback log: `.git/ak-feedback.md`.
- Merge with `/merge-agent` and `--owns .git/briefs/<id>.md`.
- Guards stay repo scripts (`guard.sh`, `guard-edit.sh`, `merge.sh`); `ak guard` work is stopped
  in agent-kit (2026-12-05).
- The guard blocks `git stash drop` and other commands that throw away work.
- Split `analyze/tests/trust_masking_episodes.rs` and `lw-support-report/src/tests.rs` before
  the next row, if still large. `build_pack` must shrink when touched.
