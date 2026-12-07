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
