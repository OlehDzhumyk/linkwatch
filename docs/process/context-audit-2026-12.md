# Context audit, December 2026 (task 0160)

Audit of the files that an agent or the coordinator reads every session. A line stays only if an
agent cannot learn it from the code, the tests, a lint message or `--help`: a command, a boundary,
a constraint that is not obvious, a privacy or secret rule. Base commit: `96e74cc`.

## How to check this ledger

Every physical line that left a file, or changed, has one row. A line that only lost emphasis or
part of its text has a row with the full old line and the new text. Blank lines are not listed.
Leading spaces are dropped. Check, for each audited file:

1. Take the lines of the file at `96e74cc`.
2. Remove every ledger line of that file.
3. The lines that are left are, in the same order, lines of the file now (the new lines are the
   additions). No other line of the old file is missing.

## Bytes

| File | Before | After |
|---|---:|---:|
| `AGENTS.md` | 6125 | 5364 |
| `CLAUDE.md` | 11 | 11 |
| `docs/process/coordinator.md` | 10272 | 8621 |
| `docs/process/rules-map.md` | 15023 | 14872 |
| `.claude/agents/architecture-reviewer.md` | 2355 | 2199 |
| `.claude/agents/golden-diff-explainer.md` | 1850 | 1707 |
| `.claude/agents/privacy-auditor.md` | 1821 | 1663 |
| `.claude/agents/quality-reviewer.md` | 1736 | 1670 |
| `.claude/skills/brief/SKILL.md` | 2376 | 1864 |
| `.claude/skills/merge-agent/SKILL.md` | 2638 | 2298 |
| total of the audited files | 44207 | 40269 |
| `tools/agent-context-bytes.sh` (`AGENTS.md` + `CLAUDE.md`) | 6136 | 5375 |
| `tools/agent-context-budget.json` | 6153 | 5644 |

## Rows by reason

| Reason | Rows |
|---|---:|
| duplicate | 22 |
| enforced by gate | 16 |
| in the code | 13 |
| history | 7 |
| emphasis | 5 |
| other | 5 |
| all | 68 |

## Kept on purpose (privacy, secrets, lab)

These rules stay in `AGENTS.md` ("Ways to hurt yourself") with the same meaning:

- 1, leaking private data: the repository is public; real sessions only in `testdata/golden/local-*`; no raw lines, home paths, LAN IPs, SSIDs, place names, router models.
- 2, loading the measuring host: no build, test or run on `ssh lab`.
- 6, secrets: never read `.env` files; never echo a password or token, or put one in a task text or commit.
- Also kept: 3 (golden files), 4 (other Docker containers and volumes), 5 (no push, no merge).

## Removed and changed lines

| File | Old line | Reason | New text |
|---|---|---|---|
| `AGENTS.md` | `` Read the linked docs; do not ask for a recap. `CLAUDE.md` only imports this file. `` | in the code: `CLAUDE.md` shows its own import | `` Read the linked docs; do not ask for a recap. `` |
| `AGENTS.md` | `` second, and names where it fails: Wi-Fi, LAN, router, ISP line, internet, DNS, or the measuring `` | in the code: the layer list is the `Verdict` enum | `` second, and names where it fails (a layer, or the measuring `` |
| `AGENTS.md` | `` host itself. Pure Rust, `#![forbid(unsafe_code)]`, no subprocesses, explicit timeouts. `` | in the code: `#![forbid(unsafe_code)]` is in every crate root (and `pattern-ratchet` blocks `unsafe`) | `` host itself). Pure Rust, no subprocesses, explicit timeouts. `` |
| `AGENTS.md` | `` - **path state**: per tick, `ok`, `link_down`, `no_ip`, `lan_down`, `isp_down`, `wan_down`, `dns_down`, `degraded`. `` | in the code: the values are the `PathState` enum | `` - **path state**: one path in one tick (`PathState`). `` |
| `AGENTS.md` | `` - **layer verdict** (`Verdict`): *where* the paths broke (`wifi_problem`, `router_problem`, `line_problem`, `mixed`, ...). `classify::verdict`. `` | in the code: the values are the `Verdict` enum | `` - **layer verdict** (`Verdict`): *where* the paths broke. `classify::verdict`. `` |
| `AGENTS.md` | `` - **attribution** (`Attribution`): *whether the network is to blame* and how sure (`network`, `inconclusive`, `observer_confirmed`, ...). `analyze::attribution`. `` | in the code: the values are the `Attribution` enum | `` - **attribution** (`Attribution`): *whether the network is to blame* and how sure. `analyze::attribution`. `` |
| `AGENTS.md` | `` Pure core: `model`, `classify`, `analyze`, `verdict`, `compare`. No sockets, no files, no clock `` | enforced by Cargo (`lw-core` depends only on `lw-model`) and ast-grep `rules/core-no-*` (each message names the fix); the module list is the crate tree | `` Pure core: `crates/lw-model`, `crates/lw-core`. Cargo and `rules/core-no-*` enforce it. `` |
| `AGENTS.md` | `` (`Utc::now`), no tokio. Time comes in the data. `` | enforced by `rules/core-no-clock.yml` ("Take the time from the data") and Cargo (no tokio in the core crates) | none |
| `AGENTS.md` | `` The core never imports an extension. A rule lives in exactly one place; search before you write one. `` | enforced by Cargo: the core crates cannot depend on the root crate that holds the extensions | `` A rule lives in exactly one place; search before you write one. `` |
| `AGENTS.md` | `` - `tools/size-ratchet.py` fails CI on a new long function or file, or when a listed old one grows. `` | enforced by `tools/size-ratchet.py` ("Split it", "Shrink it") | `` - Old long functions and files are in `tools/size-baseline.json`. When you touch one, make it smaller. `` |
| `AGENTS.md` | `` Old ones are in `tools/size-baseline.json`. When you touch one, make it smaller, then run `` | duplicate: moved into the line above (without the update command) | none |
| `AGENTS.md` | `` `... \| tools/size-ratchet.py update`. After a pure move, use `update --rekey`. `` | enforced by `tools/size-ratchet.py`: its messages name `update` and `--rekey` | none |
| `AGENTS.md` | `` entry. CI needs the trailer `` | enforced by `tools/check-trailers.py`: the message names the trailer to add (rule stays in rules-map H3a) | `` entry. `` |
| `AGENTS.md` | `` `Golden-change: <reason>` on a commit that changes any fixture file, `Baseline-change: <reason>` on a growth. `` | enforced by `tools/check-trailers.py`: the message names the trailer to add (rule stays in rules-map H3a) | none |
| `AGENTS.md` | `` - **Entry points**: CLI (`analyze`, `compare`, `support-report`, `check`), web API, live monitor. `` | in the code: `--help` lists the CLI commands | `` - **Entry points**: CLI, web API, live monitor. `` |
| `AGENTS.md` | `` Small commits (what and why). Report as the brief template says. Leave no scratch notes. `` | duplicate: every brief has its own `Report:` line | `` Small commits (what and why). Leave no scratch notes. `` |
| `docs/process/coordinator.md` | `` Plan depth follows the expected pain (owner rule, 2026-12-02). Write a spec first, and get `` | history: the date and source of the rule | `` Plan depth follows the expected pain. Write a spec first, and get `` |
| `docs/process/coordinator.md` | `` - Subtraction (owner rule, 2026-12-02): every `architecture-reviewer` report has a `` | history: the date and source of the rule | `` - Subtraction: every `architecture-reviewer` report has a `` |
| `docs/process/coordinator.md` | `` already gives, dead code. The coordinator turns each item into a task that DELETES (p2, `` | emphasis: capitals | `` already gives, dead code. The coordinator turns each item into a task that deletes (p2, `` |
| `docs/process/coordinator.md` | `` - Model roles (owner rule, 2026-12-02, for one month, until 2027-01-02; then the owner `` | history: the date and source of the rule (the end date stays) | `` - Model roles (owner rule, until 2027-01-02; then the owner `` |
| `docs/process/coordinator.md` | `` 10. A commit that changes golden files or grows `tools/size-baseline.json` or `tools/pattern-baseline.json` carries a `Golden-change:` or `Baseline-change:` trailer with the reason (`tools/check-trailers.py`, CI job `gates`). Your merge commit needs one only when the merge itself changes them. `` | enforced by `tools/check-trailers.py` (the message names the trailer; the merge-commit case is in its docstring); the rule text stays in rules-map H3a | `` 10. Trailers `Golden-change:` and `Baseline-change:`: row H3a of [rules-map.md](rules-map.md). `tools/check-trailers.py` names the fix. `` |
| `docs/process/coordinator.md` | `` 12. Freeze (owner rule, 2026-12-02): no new process mechanism (hook, gate, skill, or script for `` | history: the date and source of the rule (the end date stays) | `` 12. Freeze: no new process mechanism (hook, gate, skill, or script for `` |
| `docs/process/coordinator.md` | `` the workflow) until 2026-12-16. Then the owner measures. The queue 0157-0160 was decided `` | history: the queue 0157-0160 ends with this audit | `` the workflow) until 2026-12-16. Then the owner measures. `` |
| `docs/process/coordinator.md` | `` before the freeze. A task that adds a mechanism waits in `HANDOFF.md` "Needs owner". `` | history: the queue 0157-0160 ends with this audit | `` A task that adds a mechanism waits in `HANDOFF.md` "Needs owner". `` |
| `docs/process/coordinator.md` | `` - `/brief <id>...` (`.claude/skills/brief`): writes the brief below from task files. `` | duplicate: the `description:` of the skill says it | `` - `/merge-agent <branch>` (`.claude/skills/merge-agent`, user-only): rules 4, 10, 11 in one script. `` |
| `docs/process/coordinator.md` | `` - `/merge-agent <branch>` (`.claude/skills/merge-agent`, user-only): rules 4, 10, 11 in one `` | duplicate: the steps are in rule 4, in the skill and in the header of `merge.sh` | none |
| `docs/process/coordinator.md` | `` script: ownership (`--owns`) and removed-test stop before the merge, merge, local golden copy, `` | duplicate: rule 4, the skill and the header of `merge.sh` | none |
| `docs/process/coordinator.md` | `` CI (log to a file, only the result is printed; red undoes the merge), push, worktree removal. `` | duplicate: rule 4, the skill and the header of `merge.sh` | none |
| `docs/process/coordinator.md` | `` It stops at the first failure. Series: `--no-ci` per branch, then `--finish` once. `` | duplicate: rule 4 and the skill | none |
| `docs/process/coordinator.md` | `` - `tools/check-scenarios.py` (CI): every row of an enforced scenario table has a test named after `` | enforced by `tools/check-scenarios.py` (CI job `gates`; it names the row and the test prefix) | none |
| `docs/process/coordinator.md` | `` its id (`fn a07_…` for INCIDENT-ATTRIBUTION §7) and back. FAILURE-SCENARIOS is report-only `` | enforced by `tools/check-scenarios.py` | none |
| `docs/process/coordinator.md` | `` until its tests carry `fs_<id>_` names (task 0151). `` | enforced by `tools/check-scenarios.py`; the filter and prefix are in its `TABLES` list | none |
| `docs/process/coordinator.md` | `` - `tools/pattern-ratchet.py` (CI): no new prod `.unwrap()`, test sleep, `#[allow(`, or `unsafe`; `` | enforced by `tools/pattern-ratchet.py` (each message names the fix) | none |
| `docs/process/coordinator.md` | `` the message names the fix. After a move of files: `update --rekey`. Exception on a line: `` | enforced by `tools/pattern-ratchet.py` (messages name `--rekey` and the exception form) | none |
| `docs/process/coordinator.md` | `` `ratchet-allow(<rule>): <reason> until YYYY-MM-DD`. Raising the baseline needs `Baseline-change:`. `` | enforced by `tools/pattern-ratchet.py` and `tools/check-trailers.py` | none |
| `docs/process/coordinator.md` | `` - Agents `golden-diff-explainer` (rule 6, before a behaviour-change merge) and `privacy-auditor` `` | duplicate: the `description:` of each agent says when to run it | none |
| `docs/process/coordinator.md` | `` (every branch, cheap) in `.claude/agents/`. `` | duplicate: the `description:` of each agent says when to run it | none |
| `docs/process/coordinator.md` | `` - `CHANGELOG.md` merges with `merge=union` (`.gitattributes`): no conflict, but check for a `` | duplicate: the merge skill tells what to do with the repeated heading warning; `merge=union` is in `.gitattributes` | none |
| `docs/process/coordinator.md` | `` repeated `###` heading (the merge script warns). `` | duplicate: the merge skill tells what to do with the repeated heading warning | none |
| `docs/process/coordinator.md` | `` - After every `git commit` or `git merge`, the hook `.claude/hooks/check-trailers.sh` runs the `` | in the code: the hook is in `.claude/settings.json` | none |
| `docs/process/coordinator.md` | `` trailer gate on the branch, so a missing trailer shows at once. `` | in the code: the hook is in `.claude/settings.json` | none |
| `docs/process/coordinator.md` | `` Rejects: <one pass/fail check that FAILS on the most plausible wrong implementation>; required `` | emphasis: capitals | `` Rejects: <one pass/fail check that fails on the most plausible wrong implementation>; required `` |
| `docs/process/rules-map.md` | `` mistake. Written 2026-12-02 (task 0158). `` | history: the date and task of the first version | `` mistake. The text of H3a lives here only: `tools/check-trailers.py` names the fix, so `AGENTS.md` and C10 do not repeat it. `` |
| `docs/process/rules-map.md` | `` ## Summary `` | other: counts of rows; count the rows of the tables instead | none |
| `docs/process/rules-map.md` | `` Rows: 12 in H (H1a-H6c), 18 in C (C1-C12 with sub-letters), 30 in all. `judgment` rows: 15 (H1c, H3c, H6c, C1, C3, C4b, C5a, C5c, C5d, C5e, C6, C7, C8, C9b, C12). Rows whose enforcer is `none`: H6c, C5d, C5e, C8, C9b, C12. `` | other: counts and lists of rows that the tables show (they go stale when a row changes) | none |
| `.claude/agents/architecture-reviewer.md` | `` description: Reviews merged agent work for structure: layers, sizes, duplication, stage contracts, tests that cannot fail. Run after every 3–4 merged agent branches and before a release. `` | other: one sentence in the form "when to use"; the list of checks is in the body (stage contracts are check 4) | `` description: Review the structure of merged agent work (layers, sizes, duplication, tests that cannot fail) after every 3–4 merged branches and before a release. `` |
| `.claude/agents/architecture-reviewer.md` | `` Read-only: no Bash (with it an agent can change files). The coordinator saves the git output you `` | in the code: the `tools:` line has no `Bash` (the `need to files ...` half of the sentence stays) | `` The coordinator saves the git output you `` |
| `.claude/agents/architecture-reviewer.md` | `` 1. Layers (ADR 0001, 0007): the core imports no IO, clock, tokio or extension; surfaces hold no rules. `` | enforced by Cargo and ast-grep `rules/core-no-*` (the core imports no IO, clock, tokio or extension) | `` 1. Layers (ADR 0001, 0007): surfaces hold no rules. `` |
| `.claude/agents/architecture-reviewer.md` | `` 8. Subtraction (owner rule 2026-12-02): what can be DELETED. Workarounds that built up (a second `` | emphasis: capitals; history: the date of the rule | `` 8. Subtraction: what can be deleted. Workarounds that built up (a second `` |
| `.claude/agents/golden-diff-explainer.md` | `` description: Explains every entry of a golden fixture diff on a branch (expect*.json, snapshot*.json) and drafts the Golden-change trailer; flags entries that look like regressions. Run before merging a behaviour-change branch. `` | other: one sentence in the form "when to use"; file names and the regression flag are in the body | `` description: Explain every entry of a golden fixture diff and draft the Golden-change trailer; use before merging a behaviour-change branch. `` |
| `.claude/agents/golden-diff-explainer.md` | `` Read-only: no Bash (with it an agent can change files). The coordinator saves the git output you `` | in the code: the `tools:` line has no `Bash` (the `need to files ...` half of the sentence stays) | `` The coordinator saves the git output you `` |
| `.claude/agents/privacy-auditor.md` | `` description: Scans a branch diff of this PUBLIC repo for private data (home paths, LAN IPs, SSIDs, place names, router models, raw lines of real sessions, secrets). Cheap; run on every agent branch before merging. `` | emphasis: capitals; duplicate: the list of private data is in the body, step 2 | `` description: Scan a branch diff of this public repo for private data; use on every agent branch before merging. `` |
| `.claude/agents/privacy-auditor.md` | `` Read-only: no Bash (with it an agent can change files). The coordinator saves the git output you `` | in the code: the `tools:` line has no `Bash` (the `need to files ...` half of the sentence stays) | `` The coordinator saves the git output you `` |
| `.claude/agents/quality-reviewer.md` | `` description: Reviews behaviour: verdict accuracy, performance and security of a range of commits. Run after every 3–4 merged agent branches and before a release. `` | other: one sentence in the form "when to use" | `` description: Review the behaviour (verdict accuracy, performance, security) of a range of commits after every 3–4 merged branches and before a release. `` |
| `.claude/agents/quality-reviewer.md` | `` Read-only: no Bash (with it an agent can change files). The coordinator saves the git output you `` | in the code: the `tools:` line has no `Bash` (the `need to files ...` half of the sentence stays) | `` The coordinator saves the git output you `` |
| `.claude/skills/brief/SKILL.md` | `` description: Write a delegate brief for one or more linkwatch task files (tasks/NNNN-*.md) from the coordinator template, with owned files, the agent's CI volume and the report format. Use before delegate_task. `` | duplicate: owned files, CI volume and report format are in the body and the template | `` description: Write a delegate brief for one or more linkwatch task files from the coordinator template; use before delegate_task. `` |
| `.claude/skills/brief/SKILL.md` | `` - `Kind:` refactor (no golden change) or behaviour change (golden diff explained per entry, `` | duplicate: the template has the `Kind:` line | none |
| `.claude/skills/brief/SKILL.md` | `` `Golden-change:` trailer). `` | enforced by `tools/check-trailers.py` (the message names the trailer) | none |
| `.claude/skills/brief/SKILL.md` | `` - "Files you own" with each path or glob in backticks. `` | duplicate: the template says it ("each in backticks") | none |
| `.claude/skills/brief/SKILL.md` | `` - The `Stop when:`, `WIP:` and `Resume:` lines of the template, unchanged. `` | duplicate: "Fill the template exactly" covers it | `` - `Rejects:` one pass/fail check that fails on the most plausible wrong implementation (a `` |
| `.claude/skills/brief/SKILL.md` | `` - `Rejects:` one pass/fail check that FAILS on the most plausible wrong implementation (a `` | emphasis: capitals | none |
| `.claude/skills/brief/SKILL.md` | `` - Report: commits, test count, CI result, the output of the Rejects check, golden diff `` | duplicate: the template has the `Report:` line | none |
| `.claude/skills/brief/SKILL.md` | `` explanation, surfaces hit (AGENTS.md "Hit every surface"), what is left. `` | duplicate: the template has the `Report:` line | none |
| `.claude/skills/merge-agent/SKILL.md` | `` description: Merge finished agent branches into master - merge --no-ff, copy local golden outputs, full Docker CI, push, remove the worktree. One branch, or a series with one CI. Use after agents report done. `` | duplicate: the steps are in the body and in the header of `merge.sh` | `` description: Merge finished agent branches into master, one branch or a series with one CI; use after agents report done. `` |
| `.claude/skills/merge-agent/SKILL.md` | `` branch back. CI output goes to a log file; the script prints its path and the result only. `` | duplicate: the header of `merge.sh` says it, and the script prints the log path | `` branch back. `` |
| `.claude/skills/merge-agent/SKILL.md` | `` - CI failed (single branch): the script already undid the merge (master back at the old HEAD, `` | duplicate: the header of `merge.sh` lists what the undo does | `` - CI failed (single branch): the script already undid the merge. `` |
| `.claude/skills/merge-agent/SKILL.md` | `` new untracked files removed, local golden files restored). Read the failing gate and send the `` | duplicate: the header of `merge.sh` lists what the undo does | `` Read the failing gate and send the `` |
| `.claude/skills/merge-agent/SKILL.md` | `` last review. At 4 to 5, run the `architecture-reviewer` and `quality-reviewer` agents on the range. `` | duplicate: rule 5 of `coordinator.md` says when to run the reviewers (its number, 3-4, differs from this line, 4 to 5) | `` last review. `` |
