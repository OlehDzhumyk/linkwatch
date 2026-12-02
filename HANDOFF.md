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

Nothing. Master 6d99cb7 (plus this commit) pushed. 2026-12-02 merged, CI green each time: 0157 pattern ratchet, 0116 W4 lw-sense, 0164, 0162, 0163, 0159, 0158, 0165, 0161, 0160 and the hardening branch.
Lesson: the merge CI of 0116 was red once (0157 merged first, its baseline had the old paths; fixed by `pattern-ratchet.py update --rekey`). Merge the branch that moves files first, or rekey before the CI run.
Opus review 6e80c0b..bc05c78 done: 1 must fix (0162, merged), 8 should fix (0163 merged; 0168, 0169, 0170 open), subtraction count 7 (5 deletion tasks: 0163, 0164, 0165 merged; 0166, 0167 blocked for the owner).
**Opus review is due now:** 9 merges since bc05c78 (rule 5: every 4-5). Range bc05c78..HEAD; save the diff and log to `.git/review/` first.
Freeze: no new process mechanisms until 2026-12-16, then the owner measures (owner, 2026-12-02).
Counts (keep current): returns per branch (sent back) 0; red series 0 (one red merge CI, own cause); deletion tasks from reviews 5 (7 items; 3 done); ratchet exceptions approved 0. Merges since the last review (bc05c78): 9. Checks born from review (cumulative): 10 (list in docs/process/rules-map.md).

## Needs owner

| Question | Options | Default if no answer | Effect of each |
|---|---|---|---|
| 0167: three ratchet rules (unwrap, unsafe, allow) repeat clippy and `forbid(unsafe_code)` | drop all three; drop unwrap and unsafe, keep allow (add clippy `allow_attributes`); keep all | keep all (task stays blocked) | drop: less to maintain, no false counts (the 14 unwrap hits are test-only code). keep: the ratchet is the one place with fix messages, with known false counts until 0168 |
| 0166: key `Report::incidents` by `Verdict` (report type) | spec first, then do; skip | skip (task stays blocked) | do: deletes 3 items, a new variant breaks the build. skip: a missing `ALL` entry compiles |
| 0163: a new hop-address field in a stored sample or session | allow the field (spec first); use the existing `isp hop X (was Y)` note only | note only | field: exact analyzer, new file format. note: no format change, a note parse |
| Freeze (until 2026-12-16) and the code lints of 0165 (`unreachable_pub`) | count lints as code (allowed); count as mechanism (skip the lint) | allowed | allowed: the lint finds more dead `pub`. skip: only manual narrowing |
| 0173, 0174, 0177 (new checks from the 0158 correct pass) vs the freeze until 2026-12-16 | start after 2026-12-16 with the owner's yes; start now | after 2026-12-16 | now: the checks catch a class sooner, but the freeze says no new mechanisms. later: the three classes can repeat in the meantime |
| 0154: `LOCATED_SHARE_MIN` | 1/3 (now); other value | 1/3 | a higher value names the located layer less often; a lower value names it on thinner evidence |
| 0153: host-stall alert key | own key (now); shared key | own key | shared key lets a stall hold back an urgent outage alert |

## Next

1. Opus review (with Subtraction) of bc05c78..HEAD, due now.
2. Free tasks, run in parallel where files differ: 0169, 0170 (support-pack leftovers), 0171 (redaction matrix), 0172 (one verdict across live, analyze, reclassify), 0175 (scaling test), 0176 (ask built from its evidence), 0178 (host-stall property test), 0168 after 0167. Waiting for the freeze (owner decides): 0173, 0174, 0177. Blocked for the owner: 0166, 0167.
3. Workspace split W5-W11 (dependent chain: one worker, in order), then S1, R1, P1 release. 0152 batches and 0156 (items 1 and 4 left; item 1 moves to 0171).
4. G8, G10, G11 only if cheap; they are p3.
