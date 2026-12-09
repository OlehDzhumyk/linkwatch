# HANDOFF history (copy of d008235)

This is the full HANDOFF.md before it was cut on 2026-12-06. It is history, not current state.
Read the new HANDOFF.md first.
One change to the copy: the name of a deleted script is no longer written as a path (doc-path check).

---

# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-30. Done work is in the task files (`ak tasks list --status done`) and
CHANGELOG; this file lists only what is running and what comes next.

- `master` is at 44d975c and is pushed. Docker CI green at ff716d1: 609 tests (596 without features).
- Gates in CI: clippy, size ratchet, fmt, guard tests, machete, typos, zizmor, actionlint,
  cargo-deny, ast-grep core purity, commit trailers, TZ/locale rerun, proptest, locale coverage.
- Docker volumes need the CI tools once: `scripts/install-ci-tools.sh` (header has the command).
- Hooks block `.env` access, lab builds, Docker stop/rm, force push, push/merge/rebase from an agent worktree, `--no-verify`, and commands that throw away uncommitted work (`reset --hard`, `clean -f`, `checkout --`/`.`, `restore` without `--staged`, `stash drop|clear`; use `reset --merge` or `stash push`). The Stop hook makes a worker pass `scripts/verify-fast.sh` before it finishes. Golden and baseline changes are checked by CI trailers.
- Model roles (owner, 2026-12-02, until 2027-01-02): `gemini-4-neon` (Antigravity, thought_level high) only for cross-model work (second-family review of risky merges or before a release, independent spec review, independent research). Never as a worker. Workers, normal reviewers, researchers: Claude, Sonnet by default, Opus where the brief says (docs/process/coordinator.md, rule 5).
- After a compaction read `.git/handoff-snapshot.md` (PreCompact hook). Merge with `--owns .git/briefs/<id>.md`.
- agent-kit (`ak` 0.1.0, phase 0): `.agent-kit.toml` sets `project.main_branch = "master"`; `ak doctor`
  is clean (5 ok, 1 info). On `ak` now: `ak doctor`, `ak project`, `ak config`. Still on repo scripts
  until agent-kit phase 1+: Bash and edit guards (`guard.sh`, `guard-edit.sh`; `ak guard` is not done),
  git hooks (`ak guard --git`), `merge.sh`, `tools/agent-metrics.py` (later `ak metrics`). Do not swap them early.
- 2026-11-30 coordinator tools (merge 8a82cbe, **not pushed yet**): `scripts/ci.sh --docker` waits for one
  of `CI_SLOTS` (2) build slots, so 3–4 agents may run; `merge.sh` prints only the CI result (log in a
  file), stops when a merge removes tests, and merges a series with one CI (`--no-ci` per branch, then
  `--finish`); `tools/check-scenarios.py` enforces INCIDENT-ATTRIBUTION §7 ↔ `aNN_` tests (FAILURE-SCENARIOS
  report-only, task 0151); briefs have `Stop when` / `Resume` lines (docs/process/coordinator.md).

## Running now

PAUSED after the wave of 2026-12-05 (owner: 3 workers). Merged and pushed: 0260, 0240, 0217; local
Docker CI green on the series. All three went back once after the wave review (`gemini-4-neon` and
Claude Opus), then passed a second `gemini-4-neon` round. Owner decision: the DHCP headline
overrides a line outage only when the DHCP server changed. New tasks 0262-0266 (0265 p1: a manual
start of `release.yml` can replace a published release; do not start it by hand).
GitHub CI of that series is green (441caf9).
RUNNING (2026-12-05): 0253 and 0197 (Haiku), 0267 (UI/UX critic, Opus, `ak clip`). Then pause.
Release path left: 0265, 0241 (perf; brief ready, run it alone), 0243, 0244, 0133.
Haiku experiment (owner): count CI green first try, returns, findings; Sonnet reviews each branch.
Owner cleanup: containers `lw-clip-demo`, `lw-clip-demo2`; volumes `lw-target-clip`,
`lw-target-0240` and other `lw-target-*` of this wave.
Owner decisions open: (1) AGENTS.md rule 2 forbids builds on lab, the owner allowed device CI on all
hosts: add the exception or take lab out of `auto` while it records. (2) local fixture expectations
may be stale since 0249; check before a golden rewrite.
Post-release candidates: a reopen may miss the `seq` of a file that an old compression removes
(0259); no test that the web task ends on stop (0242).
ak feedback log: .git/ak-feedback.md (local). Device CI: every host needs the image of the current
ci/Containerfile.
Decisions for the owner (coordinator, 2026-12-03): N1 layer test now (0215); aliases later (0216); UI stays; the dead check-rule-globs script deleted; 0192 takes the report's number; 0166 and 0180 deferred to 1.0.
The lab measurement is stopped and disabled: no new measurement until a finished version exists (owner).
Opus review 6 (63fb442..640fa34, 2026-12-04): architecture 7/10, quality 7/10 (accuracy 6, performance 8, security 7); must fix: 0249 (Wi-Fi that never associated: the 0209 Wi-Fi advice cannot occur offline, offline differs from live), 0250 (M16 counts Wi-Fi WanDown as beyond the router), 0251 (ISP ticket loses network rows after the 50-row cut), 0252 (packaged compress_old starts unbounded parallel gzip). More: 0247 widened (two more spellings, now p1), 0253 (layer rank core/config), 0254 and 0255 (subtraction). Subtraction count 7. Rule for workers: split `analyze/tests/trust_masking_episodes.rs` (723 lines) and `lw-support-report/src/tests.rs` (773) before the next row; `build_pack` must shrink when touched. Release 0.14.0 (0133) and the RC (0244) now depend on 0247, 0249-0252. Merges since review 6: 0.
Opus review 5 (756f448..ec7a641, 2026-12-03): architecture 7/10, quality 6/10; must fix: 0208 (hop-unknown limit is off after one answer anywhere), 0209 (one-path headline advice and longest outage). Tasks 0208-0212; subtraction count 10. Merges since the last review: 0. No release or lab deploy before 0208 and 0209.
Opus review 4 (cd54699..756f448): architecture 7/10, quality accuracy 6/10; two must fix (0202: live view differs from a full load after a hop change; 0203: dotenv rule weaker). Subtraction count 9. Tasks 0202-0206.
Merged 2026-12-02 after review 2: 0181 (guard bypasses, Stop hook bound), 0179 (`--reclassify` agrees with live; `demote_unseen_hop` replaced by a per-tick rule), 0177 (`tools/check-doc-paths.py`), 0167 (ratchet keeps `test-sleep` and `allow`; clippy `allow_attributes` and workspace `unsafe_code = forbid`), plus the lockfile fix f9252f6 (yanked pin-project-lite and sha2 broke `cargo deny` on every branch).
Opus review 3 (fc215dc..cd54699, 2026-12-03): architecture 7/10 (1 must fix: `.env` check in `guard.sh` fails open, task 0186), quality 8/10 approve (3 should fix on `HopKnown`, task 0187). Tasks 0186-0189, subtraction count 12 (9 architecture, 3 quality). Merges since the last review: 0.
Opus review 2 (bc05c78..fc215dc): 1 must fix (0179, merged), 9 should fix, subtraction count 6 (3 deletion tasks: 0183, 0184, 0185; the deny-row item waits for the owner).
Freeze: no new process mechanisms until 2026-12-16, except checks born from review (owner, 2026-12-02).
Counts (keep current): returns per branch (sent back) 3 (wave of 2026-12-05: 0260, 0217, 0240, once each); red series 0 (merge CI red once, own cause; the deps yank was external); deletion tasks from reviews 8 (13 items; 5 done: 0163, 0164, 0165 plus the rules of 0167); ratchet exceptions approved 0. Merges since the last review (review 6): 4 (0248, 0251, 0252, 0257). Checks born from review (cumulative): 12 (10 in docs/process/rules-map.md, plus the doc-paths check and the privacy-check test). Auto mode: 8 tasks so far; false stops 2 (0179: a recursive delete of a scratch folder was denied; 0174: removal of its own exited container was denied); hook blocks, by design and not auto mode: 2 (removal of a worker's own Docker volume, and a heredoc line with a blocked phrase; 0181 fixed the git case, the Docker pattern still reads heredoc bodies). Rate 2 per 9 tasks is above 1 per 10: reported to the owner; the sample is small.

## Needs owner

Private scratch folder of the live-data worker (hard links to the session data, 519 MB; the guard denies `rm` for agents): the owner deletes the scratch folder of that worker (path in its report, thread "Test the current linkwatch master"), and the Docker volume `lw-target-livetest`.

Small follow-ups: `support_report::build_pack` keeps its own never-had-link test (`ticks == 0 && !had_link`); use `IfaceReport::never_had_link()` when that 480-line function is split (0209). The packaged config changed in 0218 (`compress_old = true`): a host with an edited config gets a `dpkg` conffile question; a deploy without a terminal must keep the old file (add to the deploy recipe, 0243). The `seed_hop` comments in `lw-core` still say "call before the first push" (0205); fix with the next `lw-core` change.

Stash: two entries made by workers by mistake can be dropped (their content is merged): `t3-0163-probe` and `WIP on t3/pattern-ratchet-scope-wall-clock` (1 line each in `git stash list`). The guard blocks `git stash drop` for agents, so the owner drops them.

| Question | Options | Default if no answer | Effect of each |
|---|---|---|---|
| 0166: key `Report::incidents` by `Verdict` (report type) | spec first, then do; skip | skip (task stays blocked) | do: deletes 3 items, a new variant breaks the build. skip: a missing `ALL` entry compiles |
| 0154: `LOCATED_SHARE_MIN` | 1/3 (now); other value | 1/3 | a higher value names the located layer less often; a lower value names it on thinner evidence |
| 0153: host-stall alert key | own key (now); shared key | own key | shared key lets a stall hold back an urgent outage alert |
| 0180: typed `IspHopChanged` event instead of the text note (stored event format) | spec first, then do; skip | skip (task stays blocked) | do: no text parse, a format change with old recordings still loading. skip: the text prefix stays a string key |
| 0192: availability in the session list (99.997%) vs the report (99.979%): which number is the product's | list; report; a third | report | the other surface changes to match |
| Delete the three `git push --force*` deny rows in `.claude/settings.json` (guard_git.py covers every spelling) | delete; keep | keep | delete: one place for the rule. keep: the rows still work when hooks are off |

## Next

Owner, 2026-12-03: product work only (except owner briefs such as 0214). At most 3 workers at once (the Mac is loaded).
Order from Fable's plan (`.git/review/0213-fable-review.md`):

1. Review 6 must-fix first: 0249 and 0250 (Opus, one after the other: both lw-core), 0251, 0252, 0247 in parallel (Sonnet); then 0217 (pack headline, found by the doc audit) (p1, Opus, all change headlines: one after the other).
2. In parallel, no shared files (Sonnet): 0211 then 0170 (lw-support-report); 0171 (redact); 0175 (lw-session tests); 0197 with 0199 (markdown); 0215 (layer test); 0214 (CI); 0218 (docs match the product).
3. 0172 after 0208. Then 0169 -> 0178 -> 0176; 0212 items 4-5 with 0189 items 2 and 4; 0198 after 0209; 0200; 0192.
3c. Diagnostics methods (owner, 2026-12-03; table: docs/DIAGNOSTICS-METHODS.md): core 0219-0228 after 0217, in id order; 0235 (IpAddr types) before 0224, 0226, 0228. Peripheral 0229-0234 wait for the release (0133).
4. 0184 (one test Sample builder) and 0216 (aliases) last: they touch most files.
5. Preparation (owner, 2026-12-03): architecture 0235 (IpAddr), 0236 (three paths agree), 0237 (format version), 0238 (memory for long sessions), 0239 (telemetry interface, before 0233/0234). Release 0240-0244 (build matrix, perf, run-web seam, deploy recipe, test on the copied session); P1 (0133) depends on them.

Parked until `ak`: 0182, 0183, 0190, 0206. Deferred to 1.0: 0166, 0180.

## Small follow-ups (moved from HANDOFF.md, 2026-12-06)

`support_report::build_pack` has its own never-had-link test: use `IfaceReport::never_had_link()`
when the function is split. A deploy without a terminal must keep the old packaged config
(`compress_old`, 0218): add to the deploy recipe (0243). Fix the `seed_hop` comments with the next
`lw-core` change (0205).

## 2026-12-06 night: owner actions moved from HANDOFF

Owner actions:
- Delete the scratch folder of the live-data worker (519 MB; path in the report of thread
  "Test the current linkwatch master") and the Docker volume `lw-target-livetest`.
- Remove containers `lw-clip-demo`, `lw-clip-demo2` and old `lw-target-*` volumes (also `lw-target-0267`).
- `git stash list` shows one old entry (not checked here); the two named before are gone.

## 1.0 lead, threads 1-3: choices made for the owner

O1-O6 defaults apply (RELEASE-1.0 §6); 0283 and
0284 stay `blocked` with a "superseded by 0300" note (their boxes describe the rejected design);
`--test-change` waived two test rewrites in 0300 (same checks, table form; reasons in the merge);
0300 round-2 should became task 0316, its nit is in 0316; A11 accepted at +10 % load time.
Thread 3: the evidence minimum is max(debounce, 3), not a fixed 3 (review F2); round-2 review
fixes merged without a third review round (2-round limit; each fix follows the reviewer's own
fix idea, with a test and a mutation check); Q3 second-family pass covers them again.

## Moved from HANDOFF (1.0 thread 3)

Owner actions: scratch folders, old containers and volumes, stash entries `t0292-gates`, `t0292-gates2`,
`t0292-gates3`: `docs/handoff-history-2026-12.md`. Pre-existing non-documentation IPs and MACs in
test fixtures (for example `compare_tests.rs`, `headline.rs`): a cleanup task is welcome.
- Unmerged, left for reading: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-brief-0300-on-base` (the round-0 0300 branch; merged work is in master).
- A worktree on a base older than 0307 still runs the old guard hook (blocks rebase): merge from
  the main checkout instead. Test a merge result first: `git merge-tree --write-tree`, `commit-tree`,
  a detached worktree, Docker.

## 1.0 lead, thread 4: choices made for the owner

0319: the surface item (caveat in JSON API, Markdown and web rows; `reconcile` in web and CLI)
moved to 0261 (A5), so 0319 stayed a refactor with no golden change. 0316 R2-5: no change (the
hop answer is a fact our load cannot make; live reads the same knowledge). 0316 F3: coded and
tested on `t3/task-0316-f3` but not merged: its second-family review showed false network blame
after a fast restart (owner row). 0320: split; the core-tree gate script waits for the owner
(`ak merge` stops ci.yml and ci.sh changes). Architecture review 2 (4 merges): must fixed in 0321;
should items in 0322, 0323; review F3 pre-existing defect in 0324.
- Moved from HANDOFF (thread 4): unmerged branches for reading `t3/718c924f`,
  `t3/implement-task-0247`, `t3/implement-task-0283`, `t3/implement-brief-0300-on-base`; perf
  numbers vary 15 % or more on the Docker VM (alternate two builds).
- Moved from HANDOFF (threads 6-7): thread 6 merged 0327 part 1; thread 7 merged 0328 (one line
  view `{v, seq}` and one `readable(v)` rule for every reader; `newer_lines` in two web endpoints;
  review round 1 Opus in `reviews/`; device CI green, pushed).
- Moved from HANDOFF (thread 9, 2026-12-07): coordinator plus waves of Opus workers (owner choice).
  Merged 0304, 0305, 0334 (HostAlert cause; gone window 1.5 ticks), 0291 (live DHCP headline),
  0331 + 0332 (restart gap from the last line; ADR 0011 cut mark), 0335 (driver reset window per
  cause), 0333 (live settle window 2(d-1) after a stall), 0336 (DHCP age from the outage start;
  typed `Report.last_dhcp_server_change`). Returns: 0291, 0331, 0334, 0333, 0336 (one each).
  0327 closed. Architecture review 5: `.git/handover/1-0-arch-review-5.md` (8/10, no must).
  Owner choice 0305 S-B: option a (cause on HostAlert; task 0334).

---

# HANDOFF before the canon rewrite (2026-12-07, end of thread 12 wave 4)

## Handoff

Updated: 2026-12-07 (thread 11). The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/process/history/handoff-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

### State

1.0 lead, thread 11 ended normally. Local master equals origin/master; device CI green.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Mode (owner): coordinator plus waves of `delegate_task` workers (claudeAgent, Opus), reviews by
Opus and the second family (gemini-4-neon); the lead does not code.
Thread 11 merged: 0344, 0293+0131, 0337, 0339 (wave 3); 0345, 0342, 0341 (debt); 0340 lw-core; 0359.
Architecture review 7: `.git/handover/1-0-arch-review-7.md` (8/10, no must). Merges since it: 1 of 4.
Done CODE criteria: R1, R2, R6, A11, C1, C2, C3, A3, A2. In part: C4, A1.

### In flight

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

### Next (ordered; RELEASE-1.0 ids)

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

### Owner decisions

2026-12-06: F3 lead decides (keep one episode). 0320 gate via ak. 0270 no approval. Local fixtures:
check. 0129 and 0238 keep both. O1 a; O2 b (IPv6 in 1.0); O3 continuous mode (0326); O4 a; O5 a
(replace chrono after 1.0); O6 the lead prepares, the owner releases.
2026-12-07: coordinator and wave mode; 0305 S-B option a. Debt wave before new work. 0348: 99.9.
0340 lw-core part merged with an owner `--no-review` waiver (split after round 2). Worker full CI
runs on the CI host, not in local Docker (AGENTS.md "Verifying").

### Needs owner

| # | Question | Options | Default |
|---|----------|---------|---------|
| A5 | Send `.git/handover/ak-feedback-2026-12-07.md` to the agent-kit coordinator (its thread refuses agent messages) | send / skip | send |
| A7 | CI hosts skipped by `CI_HOST=auto`: lab needs `ci-devices.sh check-net`, fox-lab has no image (`ci-devices.sh on`) | fix / leave | leave (one host is enough) |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |

Owner actions: drop stash entry "lead-0323-wip-tag" (an agent drop was denied).

### Rules and traps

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

## Moved from HANDOFF §1 on 2026-12-09

- Wave 18 merged 0394 and 0399 (1bae17fc4d46ed0b7d3af633886b472be632173c, CI green; nits -> 0392, 0400). Wave 17 merged 0393 (63e319e521f71a2e4ad1ef24397f55df70c93e14; nits -> 0397), 0396 = redo of 0371 (1631a63, CI green 8232d75; six old musts closed by Opus trace check; old inputs as named rows go with 0394), 0222 (232fc4b47aa7bd4a6622309fa1db48add4e4671e; r1 f1 f2 closed by Opus re-check; f3 owner) and 0395 = redo of 0379 (t3/w15-0379, 3bc4fe8012bf06e2b80cc5b322f97b9c80e29c37; new task id per agent-kit advice, ak task 0199); old branch t3/w11-live-on-base deleted. Wave 16 merged 0390 (MIN_MEASURED_SHARE 0.05; r1 f1 owner question: sum over paths or best single path). Wave 15 merged 352b468 (0371 spec + stall_oracle, CI green), 0388 (round 3; r1 f1 and r2 f1 closed by ak review verify; f2 follow-up), 0389, 0391 (CI f2382b7), w14-cleanup 0132+0189+0246 (CI green, head above). Wave 12 merged 0383 (split from w11-live), 0353, 0212 (CI d52be8a), 0380, 0375 (CI 112e01a). Wave 13 merged 0198, 0199 (CI 3df1cc5), 0384, 0386, 0387 (CI aed31f5), 0385 (CI 2e3cb8b); local-k-a snapshot files edited by the coordinator for 0198 (one busy anomaly under 20 % removed). Arch review 12: `.git/handover/1-0-arch-review-12.md` (8/10; routed to 0384-0387, 0297). Local golden check on master (base f2d4921): ok, 968 tests (closes arch 11 f6). Wave 11 merged 0382, 0310, 0309 (CI 92e2009). Wave 10 merged 0381, 0278 (`verify-linkwatch` skill). Arch review 11 and the pre-release quality
  review: `.git/handover/1-0-arch-review-11.md` (findings routed to 0376, 0377, 0379, 0380, 0382, 0383).
- Owner decisions 2026-12-08 (questionnaire): N1 0371 spec approved with the recommended answers (Q1 `Closed`, Q6 delay from the first proof); N3/N4 0379 redo with a per-path open-run API field, new branch from master; N5 0388 one test-only round 3; N6 0383 share-of-time limit in `verdict::limits`; 0222 compare part only (advice in frozen lw-router after 1.0); 0261 the Sessions list reads the report when one exists; format additions allowed: 0297 null availability, 0376 pack readiness field, 0377 dBm text from the API.
- N2 answered by the agent-kit thread 2026-12-08: add `sh scripts/verify-linkwatch.test.sh` to `scripts/ci.sh` step "agent hook and script tests" and to `.github/workflows/ci.yml:94`; not an `ak check` gate (CI container has no `ak`). Also: ci.yml:94 lacks `test-handoff-check.sh` and `test-decision-log.sh`. Task 0389 (brief needs `Gate changes allowed:`).
- Owner answers 2026-12-08 (questionnaire 2): 0390 share = best single path (task 0398); 0222 f3 polluted observer can neither confirm nor deny (task 0399); 0379 power save stays network; deep sweep not in ci/remote.conf, run in local Docker before a release and after stall-hold changes.
- Wave 19 merged 0312, 0314 (0712509730aa1ab1b2e1515067b117fedb39fd84, CI green) 0398 (r2 approve; nit -> 0403) and 0313 (approve; f1-f3 -> 0403; R4 row reworded). Lab trial run (owner 2026-12-08: allowed with CI on the same host; noise is wanted): dev .deb of 0712509 (static musl, built in local Docker, version string 0.13.0), session 20261208T112858Z started 11:28 UTC; Ethernet has no carrier, so Wi-Fi only. Observer incidents from CI load are expected in it.
- Wave 20 merged 0235 (IpAddr types), 0400 (compare and pack agree), 0401 (Now view server flags); nits closed or -> 0403; review 0400 f2, f3 -> task 0412 (p2, Opus). Lesson: do not set a worker task to `doing` on master (each merge then conflicts on the status line).
- Wave 21 merged 0397 and 0392 (f79d7887c190ffcadcef1199339586152a5eb718, CI green; nits -> 0403). 0224 approved by the owner; starts after 0412.
- Wave 22 merged 0412 (62610bdda402c833fc5ff3033328af6bd4b62774, CI green, pushed); r2 f1 -> 0413 (p2), f2 -> 0403. 0413 merged (r1 Opus approve 8/10); r1 f1, f3, f4 -> 0415 (p2), f2 -> 0414 (p3). 0402 merged after round 3 (r1 send back, r2 send back, r3 small: coordinator checked the diff, no third review); live start after our own test, live end = episode end. 0415 merged (r1 Opus approve 8/10); r1 f1-f3 -> 0416 (p2). 0416 merged (r1 Opus approve 9/10; nits -> 0414).
- Owner answers 2026-12-08 (IPv6, ADR 0012): Q1, Q2, Q4 as recommended; Q3, Q5 recommended defaults. 0228 may start. Wave 19 finish: 6370b1db498ca91e24d6ed0cb92a34acc6f46aa6, CI green.
- 0224 merged 2026-12-08 (3 rounds; r1 8 and r2 6 findings closed; DNS evidence only from classes the host uses; never-answered class is unknown; relay SERVFAIL majority -> dns_provider).
- 0414 and 0418 merged 2026-12-08 (Opus r1 merge; follow-ups in task 0436).
- Owner 2026-12-08: macOS and Windows observers and an .rpm (no Flatpak) after 1.0: tasks 0404-0411 (estimate 12-16 tasks; 0405 capability masking is the accuracy risk). Rule now: when the portable way costs nothing extra, take it (ARCHITECTURE 3.4).
- Queue: in flight 0421, 0422, 0425 (merge by id), 0326 step 1 (ADR only; owner yes before code). Next: 0420 (0414 is in), 0423 step 1. Collector briefs: grant compat_tests.rs, session-fields.txt, api-fields.txt, session_run.rs (spawn_tasks; design 4.1 says lib.rs: wrong) up front; periodic data = own Record, not EventKind. Release steps (0133): update `V=` in README and INSTALL. Then wave A per docs/design/EVIDENCE-AND-CANARY.md 4.1: 0418, 0420, 0421, 0422, 0425, 0326, 0423 step 1; UI chain 0420, 0270, 0419, 0434, 0435, 0427, 0261, 0376, 0403, 0429, 0428, 0432, 0433. Follow-ups for wave briefs: check owned files of 0226, 0228, 0152, 0376, 0403; regenerate EventKind.ts and dist after parallel merges. Release steps 0244, 0133; after 1.0: 0404-0411, 0426, 0430.
- 0443 spec §14: owner yes to all 3 (2026-12-08 evening). Step 2 in flight; step 3 (guest, ADR 0017) after it.
- 0442 done (rounds 1-3, fbedda8). 0445 merged (f44f1f5). 0446 merged 2026-12-08 (Opus r1 merge, 0 must; open nit f2 for the owner: accepting vpn_active does not silence target_network). gemini-4-neon quota out until about 2026-12-12 21:00 UTC: Opus reviews alone.
- Lesson 2026-12-08 night: a worker changed ci/remote.conf in temporary commits for extra CI runs (not on the branch). Briefs now say: never change CI files, not even temporarily.
- Lesson 2026-12-08: never put a rebase step in a worker brief either (classifier denies it; linked-worktree merges are blocked by the pre-merge-commit hook). Merge the partial branch to master, then a short round from master. ak allows 2 review rounds per model and task: a third review's findings go to a new task.

   `verify-linkwatch`; then 0244 (release candidate on the copied lab session), then 0133 (v0.14.0; deploy with the owner).
2. Next free tasks: few without owner decisions; see ak tasks list (0127, 0132, 0184, 0189, 0199-type leftovers).
3. 0371 implementation after N1. Then 0376, 0377 (owner yes); 0297 (owner yes); 0326 design; 0222 (touches frozen lw-router: owner).
4. RELEASE-1.0 rest: IPv6 0228 (+0224, 0226, 0235); A8 0198, A5 0261, A7 0222, A6 0152, A1 0310;
   C4 0309; S3-S4 (0270, 0278 done); R3-R7; Q2-Q4; release prep (O6).
