---
id: 0480
title: "Session choice: an explicit list of keys that may be absent after an upgrade; new-session test rows (batch 1 r1)"
status: done
priority: p1
size: s
depends: 0465
branch: t3/w85-batch2
---

## Why

Review reviews/2026-12-10-0465-claude-opus-5-5-r2.md f1-f3 and reviews/2026-12-10-0473-claude-opus-5-5-r1.md f1-f2. 0465 fills defaults on both sides before the compare (crates/lw-run/src/session_choice.rs). A missing key then takes the default of the NEW package, not the behaviour of the old one (old session without IPv6 probes continues under `ipv6 = auto`; a new config with `ipv6 = off` splits). One session must never mix two measurement setups.

## Done when

- [x] f1 (coordinator decision, recommended option): only keys in an explicit list (each with the version that added it and the old behaviour it equals) may be absent in the stored config; any other absent key opens a new session.
- [x] f2: rows in `upgrade_defaults_do_not_split_a_session`: `ipv6 = off` with an old meta.json (new session), an unknown stored key (new session), a changed value (new session).
- [x] f3: docs/FAILURE-SCENARIOS.md E1 row says what the test checks (no "at least 1 s" on the first gap unless asserted).
- [x] 0473 f2: the dock row of the check test can fail (the dock is not in the monitored list).
- [x] 0473 f1: CHANGELOG names that a `cdc_ether` LTE stick with a vendor MAC is now a path in auto mode (owner may revert to skip).

## How to check

Full CI on the CI host.

## Decisions

- Coordinator, 2026-12-10 (owner may revert): f1 takes the explicit list (`MAY_BE_ABSENT` in
  crates/lw-run/src/session_choice.rs). Brief b2: an absent `targets.ipv6` equals `auto`, so an
  old session continues under the default and `ipv6 = "off"` opens a new session.
- Doubt (for the coordinator): review 0465 f1 says the 0.13 behaviour is `off` (no IPv6 packet).
  `auto` equals it only while no sample records an IPv6 result (task 0462 not done). Task 0462 must
  change the row to `"off"` or say why `auto` still equals it.
- 0473 f2: the dock row lives in crates/lw-check/src/host.rs (not in this task's files); a new test
  in host/tests.rs calls `checks` with no monitored interface (a dock: no line; a phone gadget on
  the same driver: one line).

## Result

- Before: `same_measurement` filled every missing key of both sides with the defaults of this
  package, so a stored config without any key (not only a new one) continued a session.
- Now: only a key of `MAY_BE_ABSENT` (pointer, release, value its absence equals) is filled, on the
  stored side only; the rest is a raw compare. Since v0.11.0 only `targets.ipv6` was added to a
  measurement section (checked against v0.11.0, v0.12.0, v0.13.0 `src/config.rs`).
- Tests: rows in `upgrade_defaults_do_not_split_a_session` (crates/lw-run/src/tests.rs), the list
  test in session_choice/tests.rs, E1 first gap >= 0.9 s, the dock test in lw-check host/tests.rs.
