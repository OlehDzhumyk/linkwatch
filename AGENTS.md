# linkwatch: notes for AI agents

## What this is

A Linux service that measures a home connection for days on Wi-Fi and Ethernet at the same
second, and names where it fails (a layer, or the measuring host).
Pure Rust, no subprocesses, explicit timeouts. Structure: [ARCHITECTURE.md](docs/ARCHITECTURE.md).
Module rules: [CONTRACTS.md](docs/CONTRACTS.md). Decisions: [docs/adr/](docs/adr/).

## Glossary

- **path**: one interface (`wlo1`, `eth0`) probed every tick (1 s) to gateway, ISP hop, internet, DNS. `PathState`: one path in one tick.
- **layer verdict** (`Verdict`): *where* the paths broke. `classify::verdict`.
- **attribution** (`Attribution`): *whether the network is to blame* and how sure. `analyze::attribution`.
- **episode**: a run of bad ticks on one path. **incident**: overlapping episodes of different paths.
- **observer**: the measuring host. Never blame its faults (CPU, power save, USB resets) on the network.
- **masking**: a condition (busy channel, power save, gaps) that blinds a conclusion; the finding becomes `inconclusive`.
- **headline**: the sentence a person reads first. Only `verdict::headline` makes it.
- **golden fixture**: a recorded session in `testdata/golden/<name>/` with `expect.json` and `snapshot.json`.

## Structure and size rules

Crates and import order: ARCHITECTURE §3.0. Core crates are pure. Surfaces (CLI, web, support report) hold no rules.
A rule lives in exactly one place; search before you write one. A threshold is a named constant with a reason.
Limits: a function 80 lines, a file 500, a test file 800. When you touch an old long one, make it smaller; do not raise a baseline.

## Ways to hurt yourself

Enforcers: [rules-map.md](docs/process/rules-map.md).

1. **Leaking private data.** The repository is public. Real sessions only in `testdata/golden/local-*`
   (gitignored); never commit or print their raw lines, or send them to a CI host. No home paths, LAN IPs, SSIDs,
   place names, router models in commits or fixtures.
2. **Loading the measuring host.** No build, test or heavy work on it while it records. `ssh lab` does not record now: it is a CI host.
3. **Changing golden files to make a test pass.** Only an intended behaviour change may change
   `expect*.json` / `snapshot*.json`; explain each diff entry.
4. **Touching other Docker containers or volumes.** Use only volume `lw-target-local`.
5. **Pushing or merging.** Agents commit on their branch and stop. The owner's session merges.
6. **Secrets.** Never read `.env` files. No password or token in output, a task text or a commit.

## Hit every surface

The common defect is a fix on one path only. Say which applied:

- **Entry points**: CLI, web API, live monitor.
- **Verdicts**: a new `Verdict` or `Attribution` value reaches `verdict::headline`, Markdown,
  support pack, web UI, advisor, alerts.
- **Strings**: message codes (`Msg`) with English text; UI strings in
  `src/web/ui/src/locale_en.ts` and `locale_uk.ts` (natural Ukrainian, never Russian).
- **API types**: `cargo test` generates `src/web/ui/src/api/`; commit it.
  UI: from the repo root `npm ci --ignore-scripts && npm run check && npm run build`; commit `dist`.
- **Stored values**: a new field of a session has its row in `crates/lw-model/src/catalogue/`; a test names a missing one.
- **Features**: `--no-default-features` still passes.
- **Docs**: CHANGELOG `Unreleased`; a new decision gets an ADR.

## Verifying

- The Mac builds only portable crates (netlink). Commit, run `sh scripts/ci.sh --host-checks`, then
  clippy and tests of the changed crates and their dependents on a CI host. Full CI: coordinator.md rule 4.
- A change to a verdict, analysis or session rule also needs `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`
  (local Docker). First: `cp -R <main checkout>/testdata/golden/local-* testdata/golden/`.
- A test fails when the user-visible result is wrong. Never test for a known defect: fix it, or say that it is untested.

## Hand-off

Coordinator, briefs: [coordinator.md](docs/process/coordinator.md). Tasks: [tasks/](tasks/README.md); set `status` in your branch.
