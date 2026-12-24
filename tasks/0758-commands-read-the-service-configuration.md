---
id: 0758
title: "Each command reads the configuration of the service, as `level` and `mark` do"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Found by the check of the user documents (2026-12-23). Accepted by the owner, 2026-12-23. Starts after the pause.
The service reads `/etc/linkwatch/linkwatch.toml`. Without `--config`, a command uses the built-in defaults (`src/main.rs:301`); only `level` and `mark` read the file.
So `sudo linkwatch check --alert-test` sends no push, and `web token` can show the wrong address. Messages of the product tell people to type exactly these commands. 1.1.1 has the same defect.

## Done when

- [ ] Without `--config` and `LINKWATCH_CONFIG`, each command reads the service file when it exists. One function does it: `resolve` of `src/cli/level.rs` moves to a common place; no second copy.
- [ ] Without the file, the defaults apply as today. `--config` and `--data-dir` win.
- [ ] The file exists but this user cannot read it: the command says so and names `sudo`. It never goes on with the defaults without a word.
- [ ] `run` is decided on purpose: the unit gives `--config`. A person who types `linkwatch run` reads on the first line which file is used.
- [ ] A row for each command class (check, report, web, config), red without the change.
- [ ] README and INSTALL lose the text about this trap. CHANGELOG.

## How to check

The rows above; the checks of AGENTS.md "Verifying"; `verify-linkwatch` on the built program.

Files you own: `src/main.rs`, `src/cli/**`, `README.md`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0758-*.md`
