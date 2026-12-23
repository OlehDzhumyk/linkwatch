---
id: 0815
title: "The errors of the site file, the alerts and the speed test use fixed texts"
status: todo
priority: p1
size: s
depends: 0804
branch: t3/task-0815
---

## Why

Task 0804 gives the main configuration and the credentials file one rule: line, known key, fixed text. Its worker and its reviewer found three more places with another rule. The owner permitted one worker during the pause (2026-12-23).

## Done when

- [ ] A TOML error of the site file has the file, the line and a fixed text, never the source line. The rule of `crates/lw-config/src/toml_text.rs` is used again, not copied. If the layers do not permit it, the report says where the one copy goes.
- [ ] The ids of buildings, units, rooms and points stay in the texts of `crates/lw-site/src/resolve.rs`: a person needs them for the correction.
- [ ] `invalid TLS host` in `crates/lw-notify/src/on.rs` names the key `alerts.webhook_url` and not its value.
- [ ] The debug line in `crates/lw-speed/src/lib.rs` (`speed test url failed`) names the position of the address in `speed.urls`, not the address.
- [ ] The deferred nits f5 to f8 of the review of 0804 (`reviews/2026-12-23-0804-*`) are repaired in `toml_text.rs`, one table row each, or the report says why not.
- [ ] The report has a table of all other texts of these three crates that can hold a value of a file, and why each one stays.
- [ ] One table test for the site file (missing quote, wrong type, unknown key, duplicate key, multi-line text). One test for the TLS host. Each is red without the change.

## How to check

Full CI on the CI host.

Files you own: `crates/lw-site/**`, `crates/lw-notify/src/**`, `crates/lw-speed/src/**`, `crates/lw-config/src/toml_text.rs`, `crates/lw-config/src/lib.rs`, `Cargo.lock`, `CHANGELOG.md`, `tasks/0815-*.md`
