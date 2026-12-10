---
id: 0480
title: "Session choice: an explicit list of keys that may be absent after an upgrade; new-session test rows (batch 1 r1)"
status: todo
priority: p1
size: s
depends: 0465
branch:
---

## Why

Review reviews/2026-12-10-0465-claude-opus-5-5-r2.md f1-f3 and reviews/2026-12-10-0473-claude-opus-5-5-r1.md f1-f2. 0465 fills defaults on both sides before the compare (crates/lw-run/src/session_choice.rs). A missing key then takes the default of the NEW package, not the behaviour of the old one (old session without IPv6 probes continues under `ipv6 = auto`; a new config with `ipv6 = off` splits). One session must never mix two measurement setups.

## Done when

- [ ] f1 (coordinator decision, recommended option): only keys in an explicit list (each with the version that added it and the old behaviour it equals) may be absent in the stored config; any other absent key opens a new session.
- [ ] f2: rows in `upgrade_defaults_do_not_split_a_session`: `ipv6 = off` with an old meta.json (new session), an unknown stored key (new session), a changed value (new session).
- [ ] f3: docs/FAILURE-SCENARIOS.md E1 row says what the test checks (no "at least 1 s" on the first gap unless asserted).
- [ ] 0473 f2: the dock row of the check test can fail (the dock is not in the monitored list).
- [ ] 0473 f1: CHANGELOG names that a `cdc_ether` LTE stick with a vendor MAC is now a path in auto mode (owner may revert to skip).

## How to check

Full CI on the CI host.
