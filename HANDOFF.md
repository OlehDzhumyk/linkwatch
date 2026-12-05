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

PAUSED after the wave of 2026-12-05 (owner: one worker, a UI task, and a first try of `ak clip report`). Merged and pushed: 0192 (the live loop writes `availability_pct` with the report's rule; old sessions keep their stored number). New: 0261 (p2; the list and the report still differ for host incidents, restarted sessions and paths with no link; items 1-2 need an owner decision). Briefs for 0260, 0217, 0240 and 0241 are ready in .git/briefs/ (base c9d17a4; check the base before a start). Owner cleanup: two exited demo containers (`lw-clip-demo`, `lw-clip-demo2`) and the volume `lw-target-clip`. Defect, no task yet: `cargo test -p lw-web` needs `--features ts` to compile. Previous: PAUSED after the wave of 2026-12-04 (owner relay: one wave, then pause). Merged and pushed: 0258 (ratchet.test_files, privacy allow lines), 0249, 0256, 0242, 0250, 0259, 0247; review 6 must-fix items are all merged. New p1 before the release: 0260 (redaction: `bearer:` value on the next line, a 0247 regression; `bearer = S`). Release path left: 0260, 0217, 0240, 0241, 0243, 0244 (RC on the copied session), 0133 (0.14.0). Owner decisions open: (1) CI on lab: AGENTS.md rule 2 forbids builds there, the owner allowed device CI on all hosts; every worker reports it as a breach, so add the exception or take lab out of `auto` while it records. (2) The local-k-b expectations are stale since 0249 (expected change); `LINKWATCH_UPDATE_GOLDEN=1 cargo test -p lw-session golden` in Docker rewrites them; auto mode blocked it for the coordinator. Post-release candidates: 0259 worker: a reopen may miss the `seq` of a file that an old compression removes (only when no other file has a higher seq); 0242 worker: no test that the web task ends on stop, none for the signal handling of run. ak feedback log: .git/ak-feedback.md (local; open entries 9-13, 15-17). 0257 merged 2026-12-04: `ak privacy`, `ak heavy` and `ak ratchet` replaced tools/privacy-check.sh, CI_SLOTS and tools/pattern-ratchet.py (all privacy patterns now in the untracked .git/info/privacy-patterns; GitHub CI runs none of them). Device CI: every host needs the image of the current ci/Containerfile; after a change run `ci-devices.sh on --repo <path>` and `check-net` on each host, else `auto` uses only the hosts that have it. 0211 and 0170 merged. Master 63fb442 is pushed with green CI: task 0213 (target architecture: typed analyzer stages, crates W5-W11, physical move to `crates/<name>/src/`) merged 2026-12-03 after R1 and R1b. The root package holds only the binary (`src/main.rs`, `src/cli/`); the UI stays in `src/web/ui/` until `ak`. Fable's self-review and plan: `.git/review/0213-fable-review.md` (local).
Decisions for the owner (coordinator, 2026-12-03): N1 layer test now (0215); aliases later (0216); UI stays; dead `tools/check-rule-globs.py` deleted; 0192 takes the report's number; 0166 and 0180 deferred to 1.0.
The lab measurement is stopped and disabled: no new measurement until a finished version exists (owner).
Opus review 6 (63fb442..640fa34, 2026-12-04): architecture 7/10, quality 7/10 (accuracy 6, performance 8, security 7); must fix: 0249 (Wi-Fi that never associated: the 0209 Wi-Fi advice cannot occur offline, offline differs from live), 0250 (M16 counts Wi-Fi WanDown as beyond the router), 0251 (ISP ticket loses network rows after the 50-row cut), 0252 (packaged compress_old starts unbounded parallel gzip). More: 0247 widened (two more spellings, now p1), 0253 (layer rank core/config), 0254 and 0255 (subtraction). Subtraction count 7. Rule for workers: split `analyze/tests/trust_masking_episodes.rs` (723 lines) and `lw-support-report/src/tests.rs` (773) before the next row; `build_pack` must shrink when touched. Release 0.14.0 (0133) and the RC (0244) now depend on 0247, 0249-0252. Merges since review 6: 0.
Opus review 5 (756f448..ec7a641, 2026-12-03): architecture 7/10, quality 6/10; must fix: 0208 (hop-unknown limit is off after one answer anywhere), 0209 (one-path headline advice and longest outage). Tasks 0208-0212; subtraction count 10. Merges since the last review: 0. No release or lab deploy before 0208 and 0209.
Opus review 4 (cd54699..756f448): architecture 7/10, quality accuracy 6/10; two must fix (0202: live view differs from a full load after a hop change; 0203: dotenv rule weaker). Subtraction count 9. Tasks 0202-0206.
Merged 2026-12-02 after review 2: 0181 (guard bypasses, Stop hook bound), 0179 (`--reclassify` agrees with live; `demote_unseen_hop` replaced by a per-tick rule), 0177 (`tools/check-doc-paths.py`), 0167 (ratchet keeps `test-sleep` and `allow`; clippy `allow_attributes` and workspace `unsafe_code = forbid`), plus the lockfile fix f9252f6 (yanked pin-project-lite and sha2 broke `cargo deny` on every branch).
Opus review 3 (fc215dc..cd54699, 2026-12-03): architecture 7/10 (1 must fix: `.env` check in `guard.sh` fails open, task 0186), quality 8/10 approve (3 should fix on `HopKnown`, task 0187). Tasks 0186-0189, subtraction count 12 (9 architecture, 3 quality). Merges since the last review: 0.
Opus review 2 (bc05c78..fc215dc): 1 must fix (0179, merged), 9 should fix, subtraction count 6 (3 deletion tasks: 0183, 0184, 0185; the deny-row item waits for the owner).
Freeze: no new process mechanisms until 2026-12-16, except checks born from review (owner, 2026-12-02).
Counts (keep current): returns per branch (sent back) 0; red series 0 (merge CI red once, own cause; the deps yank was external); deletion tasks from reviews 8 (13 items; 5 done: 0163, 0164, 0165 plus the rules of 0167); ratchet exceptions approved 0. Merges since the last review (review 6): 4 (0248, 0251, 0252, 0257). Checks born from review (cumulative): 12 (10 in docs/process/rules-map.md, plus the doc-paths check and the privacy-check test). Auto mode: 8 tasks so far; false stops 2 (0179: a recursive delete of a scratch folder was denied; 0174: removal of its own exited container was denied); hook blocks, by design and not auto mode: 2 (removal of a worker's own Docker volume, and a heredoc line with a blocked phrase; 0181 fixed the git case, the Docker pattern still reads heredoc bodies). Rate 2 per 9 tasks is above 1 per 10: reported to the owner; the sample is small.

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
