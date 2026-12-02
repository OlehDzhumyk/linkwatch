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
- Hooks block only `.env` access, lab builds, Docker stop/rm, agent push, `--no-verify`. Golden and baseline changes are checked by CI trailers.
- 2026-11-30 coordinator tools (merge 8a82cbe, **not pushed yet**): `scripts/ci.sh --docker` waits for one
  of `CI_SLOTS` (2) build slots, so 3–4 agents may run; `merge.sh` prints only the CI result (log in a
  file), stops when a merge removes tests, and merges a series with one CI (`--no-ci` per branch, then
  `--finish`); `tools/check-scenarios.py` enforces INCIDENT-ATTRIBUTION §7 ↔ `aNN_` tests (FAILURE-SCENARIOS
  report-only, task 0151); briefs have `Stop when` / `Resume` lines (docs/process/coordinator.md).

## Running now

Nothing. Master bc05c78 pushed. Merged 2026-12-02: 0157 pattern ratchet (Sonnet), 0116 W4 lw-sense (Opus); CI green, 640 tests.
The merge CI of 0116 was red once: 0157 merged first, so its baseline had the old paths; fixed by `pattern-ratchet.py update --rekey` (bc05c78). Rule: merge the branch that moves files first, or rekey before the CI run.
Opus review 6e80c0b..bc05c78 done: 1 must fix (task 0162), 8 should fix (0163, 0168, 0169), subtraction count 7 (5 deletion tasks: 0163, 0164, 0165, 0166, 0167).
Freeze: no new process mechanisms until 2026-12-16, then the owner measures (owner, 2026-12-02).
Counts (keep current): returns per branch (sent back) 0; red series 0 (one red merge CI, own cause); deletion tasks from reviews 5 (7 items); ratchet exceptions approved 0; merges with red CI 1. Merges since the last review (bc05c78): 0.
W4 leftovers: ADR 0007 Progress line and the old paths in docs/FEATURES.md are fixed in this commit.

## Needs owner

| Question | Options | Default if no answer | Effect of each |
|---|---|---|---|
| Wave B: merge `t3/audit-workflow-hardening` (7 commits, local, CI green, not on master) | merge now; wait | wait (0159 cannot start) | merge: force-push and worktree guards, merge.sh with `--owns` and undo, read-only reviewers, PreCompact hook; resolve one HANDOFF conflict. wait: 0158, 0161, 0162-0165, 0168, 0169 can run, 0159 cannot |
| 0167: three ratchet rules (unwrap, unsafe, allow) repeat clippy and `forbid(unsafe_code)` | drop all three; drop unwrap and unsafe, keep allow (add clippy `allow_attributes`); keep all | keep all (task stays blocked) | drop: less to maintain, no false counts (the 14 unwrap hits are test-only code). keep: the ratchet is the one place with fix messages, with known false counts until 0168 |
| 0166: key `Report::incidents` by `Verdict` (report type) | spec first, then do; skip | skip (task stays blocked) | do: deletes 3 items, a new variant breaks the build. skip: a missing `ALL` entry compiles |
| 0163: a new hop-address field in a stored sample or session | allow the field (spec first); use the existing `isp hop X (was Y)` note only | note only | field: exact analyzer, new file format. note: no format change, a note parse |
| Freeze (until 2026-12-16) and the code lints of 0165 (`unreachable_pub`) | count lints as code (allowed); count as mechanism (skip the lint) | allowed | allowed: the lint finds more dead `pub`. skip: only manual narrowing |
| 0154: `LOCATED_SHARE_MIN` | 1/3 (now); other value | 1/3 | a higher value names the located layer less often; a lower value names it on thinner evidence |
| 0153: host-stall alert key | own key (now); shared key | own key | shared key lets a stall hold back an urgent outage alert |

## Next

1. Wave A+ (no file overlap, run in parallel): 0162 (p1, support-pack times, Sonnet), 0163 (Opus, hop rule), 0164, 0165 (Sonnet). 0168 after 0167. 0169 after 0162.
2. Wave B (owner order): 0158, 0159 (needs the merge of `t3/audit-workflow-hardening`), then 0161, then 0160 last.
3. Next Opus review (with Subtraction) after 4-5 merges; the count starts at bc05c78.
4. Workspace split W5-W11 (dependent chain: one worker, in order), then S1, R1, P1 release.
5. G8, G10, G11 only if cheap; they are p3. 0152 batches and 0156 (Sonnet).
