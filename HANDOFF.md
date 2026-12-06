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

Night run, wave 1 (started 2026-12-06). Coordinator thread: the first night chat.

| Task | T3 thread (delegate id suffix) | Next action |
|---|---|---|
| 0277 merge gate (Opus) | night-w1-0277 | level 1 + level 2 (neon) review, then merge |
| 0268 no-data row (Sonnet) | night-w1-0268 | level 1 review, then merge |
| 0280 CVE spec (Opus) | night-w1-0280 | merge the docs; owner reads it |

## Night plan (owner, 2026-12-06)

Owner: "you may drive to 1.0; do not worry about device tests; do what you really can. I would
like to see a CVE analyzer. I am going to sleep, so the work must continue."

- At most 6 waves. One wave per thread; the next wave is a T3 scheduled task (once).
- Stop earlier: the same series red twice, or each next task needs the owner or a device.
- No release, no tag, no deploy, no `ssh`, no device CI: local Docker only.
- ORDER (owner, 2026-12-06, newest, wins): "first of all I want a very high quality collector of
  the situation, then a quality analyzer of it." So: (1) collector: audit, then its fixes, 0235,
  0237, 0219-0221, then 0223-0231; (2) analyzer: audit fixes, 0172, 0236, 0222, `compare` 0.00 % defect
  from 0268, 0241 perf, 0238; (3) 0269, 0279, 0265, 0243; (4) CVE analyzer, then apartment editor.
  Clarified: (3)-(4) are not dropped. Start them when the coordinator is confident in collection and
  analysis (audit must-fix findings closed) and time remains.
  Collector changes are tested with synthetic inputs only: say so for each (no device test).
- Skip: 0134, 0135, 0244 (device, owner or private data), the release 0.14.0 itself.
- CVE: the owner request overrides the ROADMAP "Before 1.0" freeze for CVE only.
- Owner added (2026-12-06): if time remains, follow `docs/ROADMAP.md`. Wants a proper apartment
  editor (ROADMAP §1). Keep quality, architecture and speed. A tool that is useful in general may
  be requested from `ak` (agent-kit): log it in `.git/ak-feedback.md` and send it to its coordinator.
- Editor: wave 2 = Opus spec + mockup, then build.
- Quality: run `architecture-reviewer` + `quality-reviewer` after 4 merges. Speed: 0241 first.
- Cap raised from 4 to 6 waves.
- Owner (2026-12-06): "if the usage limit hits, you may continue." Watchdog: a T3 scheduled task,
  hourly, bound to the current coordinator thread ("linkwatch night watchdog (wave 1)"). Each new
  wave thread creates its own watchdog first; the old thread deletes its own at the end of its wave.
- Owner (2026-12-06, later): "you may make UI changes, write as you want; just make sure the work is
  productive and of good quality." Coordinator reading: no owner approval of mockups, specs, CLI
  flags or API fields during this night run. Merge after review. Keep: spec before build; a mockup
  and screenshots for UI; level 2 review on risk paths (web write of `site.toml`); additive
  changes only to stored formats. Still no release, tag or deploy. Report each such choice.

## Next (ordered)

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
