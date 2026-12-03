# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `tools/tasks.py next`, `tools/tasks.py list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-30. Done work is in the task files (`tools/tasks.py list --status done`) and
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

Running (auto mode): live-data test of master on the 5-day lab session (read-only, Docker; defects become task files). 0174 spec is done on `t3/fail-first-check-spec` (b376a93), waiting for the owner. The lab measurement is stopped and its autostart is disabled (owner, 2026-12-03): no new measurement until a finished version exists. Live-data test of master on the 5-day lab session is merged (f5a2d00): 11 defects, tasks 0191-0201 (0191 p1: drops 1-3 s after a Wi-Fi scan blamed on the network, 25% of network incidents; 0192 needs the owner: which availability number is the product's). No panic; analyze 10-19 s, 45-58 MB. Master 270a2c3 pushed (0187 merged, CI green); 0191 merged (756f448, CI green); check on the real session and Opus review 4 (cd54699..756f448) running; Master f5a2d00 pushed; 0174 spec, 0188 and 0186 merged 2026-12-03 (CI green); 0187 running (Opus); CI green at every merge. 0168 and 0173 merged (ratchet scope fixes, rule `test-wall-clock` with 34 baselined hits; the unbounded-wait rule is not encodable, written in the rules map).
Merged 2026-12-02 after review 2: 0181 (guard bypasses, Stop hook bound), 0179 (`--reclassify` agrees with live; `demote_unseen_hop` replaced by a per-tick rule), 0177 (`tools/check-doc-paths.py`), 0167 (ratchet keeps `test-sleep` and `allow`; clippy `allow_attributes` and workspace `unsafe_code = forbid`), plus the lockfile fix f9252f6 (yanked pin-project-lite and sha2 broke `cargo deny` on every branch).
Opus review 3 (fc215dc..cd54699, 2026-12-03): architecture 7/10 (1 must fix: `.env` check in `guard.sh` fails open, task 0186), quality 8/10 approve (3 should fix on `HopKnown`, task 0187). Tasks 0186-0189, subtraction count 12 (9 architecture, 3 quality). Merges since the last review: 0.
Opus review 2 (bc05c78..fc215dc): 1 must fix (0179, merged), 9 should fix, subtraction count 6 (3 deletion tasks: 0183, 0184, 0185; the deny-row item waits for the owner).
Freeze: no new process mechanisms until 2026-12-16, except checks born from review (owner, 2026-12-02).
Counts (keep current): returns per branch (sent back) 0; red series 0 (merge CI red once, own cause; the deps yank was external); deletion tasks from reviews 8 (13 items; 5 done: 0163, 0164, 0165 plus the rules of 0167); ratchet exceptions approved 0. Merges since the last review (cd54699): 5 (0174 spec, 0188, 0186, the live-data tasks, 0187): the next Opus review is due. Checks born from review (cumulative): 12 (10 in docs/process/rules-map.md, plus the doc-paths check and the privacy-check test). Auto mode: 8 tasks so far; false stops 2 (0179: a recursive delete of a scratch folder was denied; 0174: removal of its own exited container was denied); hook blocks, by design and not auto mode: 2 (removal of a worker's own Docker volume, and a heredoc line with a blocked phrase; 0181 fixed the git case, the Docker pattern still reads heredoc bodies). Rate 2 per 9 tasks is above 1 per 10: reported to the owner; the sample is small.

## Needs owner

Private scratch folder of the live-data worker (hard links to the session data, 519 MB; the guard denies `rm` for agents): the owner deletes the scratch folder of that worker (path in its report, thread "Test the current linkwatch master"), and the Docker volume `lw-target-livetest`.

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

1. Finish: 0174 spec (owner decides after it), 0168 then 0173. Then 0182 (merge.sh test-removal and glob), 0183 (dead text in hooks), 0184 (one `Sample` builder; 0179 is merged), 0185 (docs).
2. Free: 0169, 0170 (support-pack leftovers), 0171 (redaction matrix), 0172 (one verdict across live, analyze, reclassify), 0175 (scaling test), 0176 (ask built from its evidence, plus the review 2 note), 0178 (host-stall property test). Blocked for the owner: 0166, 0180.
3. Defect tasks 0191-0201 from the live-data test: 0191 first (after 0187 merges: both touch the analysis code), then 0193-0196.
4. Review 3 tasks: 0186 and 0188 merged; 0187 (Opus spec first; also settles 0172), then 0188, 0189 (after 0187). 0190 (Python tools strict types and ruff) is blocked: the owner said to write no types for tools that `ak` will replace.
4. Workspace split W5-W11 (dependent chain: one worker, in order), then S1, R1, P1 release. 0152 batches and 0156 (items 1 and 4 left; item 1 moves to 0171).
5. G8, G10, G11 only if cheap; they are p3.
