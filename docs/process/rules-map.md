# Rules map: what enforces each rule

Every rule of [AGENTS.md](../../AGENTS.md) "Ways to hurt yourself" (H1-H6) and of
[coordinator.md](coordinator.md) "Rules for the coordinator" (C1-C13) has a row. A rule that a
person must remember is broken sooner or later (ADR 0008), so each row names what stops the
mistake. The text of H3a lives here only: `tools/check-trailers.py` names the fix, so `AGENTS.md` and C10 do not repeat it.

Enforcer kinds:

- `test`: a test fails. `gate`: a script or file that fails or blocks (ratchet, trailer check,
  `merge.sh`, `.gitignore`). `ratchet`: a baseline that may only shrink. `hook`: a Claude Code
  hook; a seatbelt, it can be bypassed (ADR 0008). `ci`: a CI job or step.
- `judgment`: a person or a reviewer agent must notice. Nothing fails. Each such row has one
  failure example. An example from the repository history is marked with its commit or task.
  Where history has no case, the row says so; no example is invented.

A row may have a sub-letter (H1a, H1b) when one rule has parts with different enforcers.
The column "Gap" says what the enforcer does not catch.

## AGENTS.md "Ways to hurt yourself"

| # | Rule | Kind | What enforces it | Gap, or failure example |
|---|---|---|---|---|
| H1a | Real sessions only in `testdata/golden/local-*`; never commit raw lines | gate | `.gitignore` (`testdata/golden/local-*/`) | A file copied out of `local-*` by hand is not stopped. |
| H1b | No home paths or e-mail addresses in commits, fixtures, docs | gate | `ak privacy` (task 0257) in `scripts/ci.sh` on the host (also before the device CI) and in `scripts/verify-fast.sh`; `ak privacy --staged` in the pre-commit hook from `tools/install-hooks.sh` | All patterns, generic and owner words, live in the untracked `.git/info/privacy-patterns`. GitHub CI has no `ak` and no patterns: a clone without that file checks nothing. |
| H1c | No LAN IPs, SSIDs, place names, router models; never print raw lines of a real session | judgment | Agent `privacy-auditor` (`.claude/agents/privacy-auditor.md`), run by the coordinator on every branch | Example (commit 32400c9, task 0155 item 4): a `lw-model` test used a private-range LAN address (`192.168.0.x`) and not a documentation address. It passed CI and the hook; the Opus review found it. |
| H2 | No build, test or run on `ssh lab` | hook | `.claude/hooks/guard.sh` (pattern `ssh lab ... cargo\|rustc\|npm\|make`); rows in `.claude/hooks/guard.test.sh`, run by CI job `test` ("Agent hook tests") | Another command over `ssh lab` (a script, `python3`) passes. Reason: ADR 0005. |
| H3a | A commit that changes a golden fixture or grows a baseline carries `Golden-change:` or `Baseline-change:` | gate | `tools/check-trailers.py` (self-test `tools/test_check_trailers.py`); CI job `gates`, step "Commit trailers"; `scripts/ci.sh` on the host; hook `.claude/hooks/check-trailers.sh` | The text of the reason is not judged. |
| H3b | A refactor does not change any `expect*.json` or `snapshot*.json` | test | Golden tests: `crates/lw-session/src/analysis_tests/golden_tests.rs` (run by `cargo nextest run`) | Update mode rewrites the files; then only H3a speaks. |
| H3c | Change a golden file only for an intended behaviour change, and explain each entry | judgment | Agent `golden-diff-explainer` (`.claude/agents/golden-diff-explainer.md`) and the owner's read (C6) | No case of a file changed "to pass" in history. Near case (task 0146): `expect.json` said `line_problem` and `expect-reclassified.json` said `upstream_problem` for one session. Both passed their tests, and the wrong answer sat in a golden file until review. |
| H4 | Do not touch other Docker containers or volumes; use your own target volume | hook | `.claude/hooks/guard.sh` (`docker stop\|kill\|rm\|restart\|system prune`, `volume rm\|prune`); rows in `.claude/hooks/guard.test.sh` | `docker compose down`, or a run with another agent's `TARGET_VOLUME`, passes. |
| H5 | Agents commit on their branch and stop; no push, no merge, no force push | hook | `.claude/hooks/guard.sh` with `.claude/hooks/guard_git.py` (worktree push, merge, rebase; force push and `--mirror`, `--delete`, `:ref` pushes anywhere; commands that throw away uncommitted work); `permissions.deny` in `.claude/settings.json`; rows in `.claude/hooks/guard.test.sh` | The hook checks commands an agent types, not what a script runs inside, and not an alias set earlier with `git config`. A push from the main checkout is allowed (the coordinator works there). |
| H6a | Never read or write `.env` files | hook | `.claude/hooks/guard.sh` and `.claude/hooks/guard-edit.sh`; `permissions.deny` in `.claude/settings.json` | A secret that sits in another file name is not known to the hook. A `.env` path built at run time (`$(echo .e)nv`, `cat .e*`) is not seen. Quoted text that holds the name in quotes or brackets is blocked, also when it is only text. Fixed in 0203: the name in quoted code, after `@` or `:`, with `*` or `.bak`. Fixed in 0186: `cat ".env" && echo "a b"` and a `.env` line in a heredoc that a shell reads. |
| H6b | A secret never enters a commit | ci | CI job `secrets` (`gitleaks`) | It scans the history after the push. |
| H6c | Never echo a password or token, or put one in a task text | judgment | none | No case in history. The failure: an agent copies a token into a task file or a report; the file is public and gitleaks sees only token shapes it knows. |

## docs/process/coordinator.md "Rules for the coordinator"

| # | Rule | Kind | What enforces it | Gap, or failure example |
|---|---|---|---|---|
| C1 | One task, one agent, one worktree branch; brief from the template; plan depth follows the expected pain | judgment | Skill `/brief` (`.claude/skills/brief/SKILL.md`) writes the brief; `ak tasks check` (`scripts/ci.sh`, `scripts/verify-fast.sh`) checks task file fields only | Example (task 0150 item 2, then 0154): a headline rule change sat inside a p3 "nits" task whose text said "None changes a verdict". No plan, no spec. Review found three inputs with a wrong headline (must fix). |
| C2 | At most two agents compile at the same time | gate | `scripts/ci.sh --docker` takes a slot of `ak heavy` (`heavy.slots`, default 2) | A `cargo` run outside `ci.sh` does not take a slot. |
| C3 | Do not give two parallel agents the same file; name the files each owns; a chain of dependent tasks goes to one worker | judgment | `.claude/skills/merge-agent/merge.sh --owns <brief>` stops a branch that touches a file outside its own "Files you own" | It compares one branch with its own brief, never two briefs with each other. Near case, no clash in history: tasks 0157 and 0159 both own `docs/process/coordinator.md`, and tasks 0158 and 0159 both name `HANDOFF.md` and `CHANGELOG.md`. Only a `depends` field, a "do not edit" line and `merge=union` for `CHANGELOG.md` keep them apart. |
| C4a | Before a merge: stop on a file outside the brief, removed tests, an empty branch, a raised ratchet baseline, changed lint or compiler config; red CI undoes the merge | gate | `.claude/skills/merge-agent/merge.sh`; rows in `.claude/skills/merge-agent/merge.test.sh` (CI job `test`, "Agent hook tests") | Tests that pass are not proof of a mergeable change; the owner and reviewers read the diff. The config list is fixed in `.claude/skills/merge-agent/gates.py`; a new linter file name is not known until it is added. A baseline with a name outside `*baseline*` or `*budget*` is not checked. Not protected: the gate files themselves (`scripts/ci.sh`, `.github/workflows/`, `.claude/hooks/`) and `[profile.*]` in a Cargo.toml. |
| C4b | Merge one branch at a time, in an order that keeps the series green; GitHub CI green before a release; brief saved to `.git/briefs/<id>.md` | judgment | `.github/workflows/release.yml` job `verify` re-runs clippy and tests at the tag (not the `gates` job) | Example (commit bc05c78, HANDOFF 2026-12-02): task 0157 merged before the W4 branch moved files, so its baseline had the old paths. The merge CI of 0116 was red once; fixed by `update --rekey`. |
| C5a | After every 4-5 merged branches and before a release, run `architecture-reviewer` and `quality-reviewer` on the range; fix must-fix first | judgment | `HANDOFF.md` "Counts" ("Merges since the last review"); nothing fails when the count is high | Example (task 0140): the quality review of the redaction code found three secrets that the support pack still leaked, in code that had passed CI. Without the review, nothing finds that class. |
| C5b | Reviewers are read-only | gate | `tools: Read, Grep, Glob` in `.claude/agents/architecture-reviewer.md`, `.claude/agents/quality-reviewer.md`, `.claude/agents/privacy-auditor.md`, `.claude/agents/golden-diff-explainer.md` | The list belongs to the agent type; a general agent used as a reviewer has `Bash`. |
| C5c | Every architecture report has a "Subtraction" section; each item becomes a task that deletes; the count goes to HANDOFF | judgment | Prompt item 8 and the report format in `.claude/agents/architecture-reviewer.md`; nothing checks that a task is made | Example (task 0164): the `core-no-tokio` ast-grep rule stayed after Cargo enforced the same thing (ADR 0007). It was found by the 2026-12-02 review. Task 0167 is the same kind. |
| C5d | Findings are `CONFIRMED` or `PLAUSIBLE`; the fixer reproduces first; only the coordinator rejects a `CONFIRMED` one; a re-check is a fresh reviewer (one model); at most 2 review rounds; large reports are files | judgment | none (task text and brief) | Example (task 0155, coordinator note): the agent ticked the first box without running the new rows against the old code. Related failure (task 0147): its test pinned the defect it should have caught. |
| C5e | Second model family for a risky branch or series; model roles (neon only cross-model, workers on Claude) | judgment | none | No case in history: the rule dates from 2026-12-02. The failure it prevents: a risky merge (hooks, store format, exit codes) reviewed only by the model family that wrote it. |
| C6 | A behaviour change goes in its own branch; its golden diff is explained and shown to the owner before the merge | judgment | The trailer gate of H3a forces a non-empty reason; `.claude/agents/golden-diff-explainer.md` drafts the explanation | The gate cannot tell if the explanation is true, nor if the change has its own branch. A golden diff exists only if a fixture covers the case. Example (task 0150 item 2): the headline change had no fixture that covered it, so no diff was shown; see task 0154. |
| C7 | Deploy from GitHub release files, never build on lab; never deploy without the owner watching; own deploy key | judgment | `.claude/hooks/guard.sh` blocks builds over `ssh lab` (H2). `scripts/deploy.sh` does not exist yet | Example (ADR 0005): builds on lab loaded the CPU of the host that records the session and made observer incidents in the data. The guard covers builds only, not an unwatched deploy or the key choice. <!-- doc-path-allow: the deploy script is not written yet until 2027-01-31 --> |
| C8 | If an agent stops, the coordinator restarts it from its branch (same worktree, same brief); the brief's `WIP:` and `Resume:` lines | judgment | none (the `WIP:` and `Resume:` lines in the brief template) | No case in history: `HANDOFF.md` counts 0 returned branches. The failure: a new agent in the same worktree starts again from item 1 and rewrites commits that exist. |
| C9a | Before a compaction, write a git snapshot | hook | `.claude/hooks/precompact-snapshot.sh` (`PreCompact` in `.claude/settings.json`) | The agent must read `.git/handoff-snapshot.md` after the compaction. |
| C9b | Owner decisions in a "Needs owner" table; start from `HANDOFF.md` and `ak tasks next`; end the session by updating `HANDOFF.md`; keep the four Counts; unattended-run stop rules | judgment | none | Example (`HANDOFF.md` on 2026-12-02): the header says "Updated: 2026-11-30" and "`master` is at 44d975c", while master is at a745d64 and the file holds 2026-12-02 entries. A reader cannot tell which line is current. |
| C10 | A commit that changes golden files or grows a baseline carries the trailer | gate | Same as H3a: `tools/check-trailers.py`, CI job `gates`, `scripts/ci.sh`, hook `.claude/hooks/check-trailers.sh` | Same as H3a. |
| C11 | After a merge that changed golden output, copy `testdata/golden/local-*/*.json` into the main checkout | gate | `.claude/skills/merge-agent/merge.sh` step 4 does the copy (and restores the files after a red CI) | A merge by hand, without the script, skips the copy. |
| C12 | Freeze until 2026-12-16: no new process mechanism (hook, gate, skill, workflow script) | judgment | none (rule text; a task that adds a mechanism waits in HANDOFF "Needs owner") | No case in history: the rule dates from 2026-12-02. The failure: a new gate added during the freeze, so the owner cannot tell what the 2026-12-16 measure shows. |
| C13 | Workers run in auto mode (`runtimeMode: "auto"`, worktree); count false stops, report above 1 per 10 tasks | judgment | none (rule text; the count is in HANDOFF "Counts") | No case in history: the rule starts 2026-12-02 |



## Classes of review findings (correct pass, 2026-12-02, task 0158)

Source: the findings of the Opus reviews and the quality review, as task files 0140-0156 and
0162-0170 (ranges 76cb64e..893adbd, 893adbd..f7b6fa5, f7b6fa5..90983be, 90983be..6e80c0b,
6e80c0b..bc05c78). A class needs 2 or more cited findings. "Level" is the highest level that
can encode the class: architecture or API, types, lint or ratchet with a fix message, test,
prose last. The next pass counts again from this list; a "watch" item that is seen a second
time becomes a class.

| Class | Count | Evidence (task, item) | Level | Task |
|---|---|---|---|---|
| Redaction misses a spelling of a secret | 5 | 0140, 0142, 0148, 0155, 0156.1 | test (a free-text input has no type) | 0171 |
| One rule in several places, the copies disagree (live, analyze, reclassify, surface) | 5 | 0146, 0153.1, 0154.3, 0155.1, 0163.2 | architecture (one function); proof by test | 0163 and 0166 (exist); 0172 (agreement test) |
| A test depends on the wall clock or waits without a bound | 4 | 0141.5, 0148, 0149, 0155.3 | ratchet with a fix message | 0173 (done): rule `test-wall-clock` of `ak ratchet` (`.agent-kit.toml`, task 0257; 35 hits baselined). The unbounded wait (`loop` or `while` with `.await`, no `timeout`) is not encodable: of 9 such loops in today's tests, 6 are bounded by a `timeout` around the loop or by a deadline assert, and 3 are test servers that run until the test ends; no regex tells them from a hang. A review item |
| A test does not prove the fix (pins the defect, cannot fail, not run on old code) | 3 | 0147, 0163.3, 0155 (coordinator note) | test (fail-first or mutation) | 0111 (exists, p3, core only); 0174 (spec) |
| Work grows faster than the session; CI runs no perf test | 4 | 0140, 0141.4, 0143, 0150.3 | test | 0175 |
| The support pack states a claim from one set and shows evidence from another | 5 | 0150.1, 0154.2, 0162, 0170, 0169.1 | types | 0176 (0169, 0170 exist) |
| A doc names a path or rule that a move or delete removed | 4 | 0155.5, 0156.3, HANDOFF W4 leftovers (92de979), 0164.2 | ratchet with a fix message | 0177 |
| One state machine (`OverrunHold`) is fixed again and again | 4 | 0141.1, 0147, 0153.2, 0169.2 | test (property, with an oracle) | 0178 |
| Verdicts keyed by strings, or a list kept by hand | 2 | 0154.3, 0166 | types | 0166 (exists, blocked for the owner) |
| Code or a rule stays that something else already does | 4 | 0145.1, 0164, 0165, 0167 | lint (`unreachable_pub`, `allow_attributes`) | 0165, 0167 (exist) |
| A gate counts the wrong thing (generated code, test scope, regex) | 3 | 0144.2, 0167, 0168 | test of the gate (each rule has a known-bad input) | 0167, 0168 (done) |
| A comment or doc states behaviour the code does not have | 3 | 0145.3, 0153.3, 0163.2 | test when the claim can be tested (0172); else prose | none: prose stays a review item |

Watch (seen once, no task):

- Wrong Ukrainian plural form locked in by a test (0169.1). Next sighting: add a plural table for every UK count string.
- A private-range IP address in a test (0155.4). `ak privacy` has no IP pattern (row H1c).
- A baseline number out of date (0156.4: `tick_loop` at 140, real 138).
- A helper in the wrong module (0143: `overlapping()` in `cross_path.rs`).

Not encodable by a check today: the unbounded wait loop in a test (task 0173 tries a rule and
says so if a regex cannot find it); a claim in a comment that has no test.
