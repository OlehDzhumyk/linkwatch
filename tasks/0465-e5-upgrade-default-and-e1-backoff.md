---
id: 0465
title: 0152 batch 2 follow-ups: E5 upgrade with a new default field, E1 backoff assert
status: done
priority: p2
size: s
depends: 0152
branch: t3/w84-batch1
---

## Why

Review of 0152 batch 2 (branch t3/w61-0152b2, recorded under this task because 0152 has no round 3): f1, the E5 test models an upgrade only as a changed speed setting. A new package that writes a new field with its default inside a measurement section (for example `/targets`) can make `same_measurement` (crates/lw-run/src/session_choice.rs:22) open a new session after an upgrade, against E5. f2, the E1 test does not check the bounded, doubling backoff. Kind: collector. Model: Sonnet.

## Done when

- [x] E5 row: an old meta.json without a new default key, a new config that writes it -> the session continues. If it is red now, fix session choice (compare with defaults filled in) and write the cause here.
- [x] E1 asserts the restart gaps: the second gap is at least the first and at least 1.9 s (lower bounds only, no upper wall-clock bound below 30 s).
- [x] docs/FAILURE-SCENARIOS.md E5 line states what is tested.
- [x] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; local golden check if session choice changes.

## Result

- E5 was red: `same_measurement` compared the raw stored JSON of each measurement section, so an
  old meta.json without `targets.ipv6` (task 0228, Unreleased) against a new config that writes
  it opened a new session. Cause: a section object with one more key is not equal. Fix
  (crates/lw-run/src/session_choice.rs `with_defaults`): both sides are read as this package
  reads a config (missing keys take their defaults) and written again before the compare. A
  stored config that this package cannot read (an unknown key) stays raw, as before.
- Tests: `fs_e05_b_a_new_package_that_writes_a_new_default_key_continues_the_session`;
  E1 asserts the gaps between the three starts (second >= first, second >= 1.9 s; no upper bound).
- No new Verdict, cause or Attribution; no golden file changes.
