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
| `docs/process/coordinator.md` | 10272 | 10272 |
| `docs/process/rules-map.md` | 15023 | 15023 |
| `.claude/agents/architecture-reviewer.md` | 2355 | 2355 |
| `.claude/agents/golden-diff-explainer.md` | 1850 | 1850 |
| `.claude/agents/privacy-auditor.md` | 1821 | 1821 |
| `.claude/agents/quality-reviewer.md` | 1736 | 1736 |
| `.claude/skills/brief/SKILL.md` | 2376 | 2376 |
| `.claude/skills/merge-agent/SKILL.md` | 2638 | 2638 |
| total of the audited files | 44207 | 43446 |
| `tools/agent-context-bytes.sh` (`AGENTS.md` + `CLAUDE.md`) | 6136 | 5375 |
| `tools/agent-context-budget.json` | 6153 | 6153 |

## Rows by reason

| Reason | Rows |
|---|---:|
| in the code | 7 |
| enforced by gate | 7 |
| duplicate | 2 |
| all | 16 |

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
