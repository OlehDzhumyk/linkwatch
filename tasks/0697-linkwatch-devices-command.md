---
id: 0697
title: "The command `linkwatch devices`, and the documentation of the device history"
status: todo
priority: p1
size: m
depends: 0695, 0696
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 3.3, 5, 6.3 and 8.3. For a service without a screen this command is the way to say yes.

## Done when

- [ ] The commands of section 8.3, with the way to the service of `linkwatch web home`. The code is shared, not copied.
- [ ] `on` shows the warning of this network with its options and asks for `yes`. Without a terminal it needs `--yes` and `--network`. Another network now: exit code 1 and nothing stored (test).
- [ ] `mask` and `delete --all` show what they do not do (section 6.3) before the question.
- [ ] `delete --all` works with a stopped service, and refuses when the lock is held and nobody answers (tests).
- [ ] Each text from the network goes through `printed` (test with an escape sequence).
- [ ] `linkwatch web home on` names the option after its own question and does not turn it on.
- [ ] LIMITS has rows for: the passive list, "not seen" is not "left", hidden ids, VRRP and macOS, a copied network, about 1 minute after a move, `lan_s` with home mode on. STORE has the file. INSTALL has: remove, downgrade, backup. CONTRACTS has the rule "no raw value outside the file".
- [ ] `delete --all` names the paired devices of `meters.toml`, if there are any, and the command that forgets them. It does not say that nothing stays.

## How to check

The tests; the checks of AGENTS.md "Verifying"; the skill `verify-linkwatch` with a fake network.

Files you own: new `src/cli/devices.rs`, new `src/cli/devices/**`, `src/cli/mod.rs`, `src/cli/web_home.rs`, `src/cli/web_approve.rs`, `src/main.rs`, `docs/LIMITS.md`, `docs/STORE.md`, `docs/INSTALL.md`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0697-*.md`
