---
id: 0512
title: Six web-token CLI tests fail in the release-profile test run of release.yml
status: done
priority: p1
size: xs
depends:
branch: t3/task-0512-release-tests
---

## Why

The release run for tag v1.0.0-rc.1 (GitHub Actions run 48705229076, 2026-12-11) failed in the
verify job: `cargo test --locked --release` on a normal runner user. Six tests in
`src/cli/web_token/tests.rs` fail with "is owned by user id 1001, not root". The owner rule in
`crates/lw-config/src/credentials.rs` (`test_owner`) trusts a test directory only with
`cfg!(debug_assertions)`, by design (review 0440 r2 f7: a release build never trusts a non-root
owner). `ci.yml` runs the tests in the dev profile, so it never saw this. Nothing was published.

## Done when

- [x] The tests that need the test switch run only where it exists (debug assertions); the release-profile run passes as a normal user.
- [x] A release-profile test (`cfg(not(debug_assertions))`) shows the switch is off: a file in a `trust_test_dir` directory owned by a non-root user is refused with the "not root" error.
- [x] No change to the production owner rule.

## How to check

`FULL=1 ak ci remote` GREEN, and `cargo test --locked --release` passes as a non-root user (CI host or local Docker with `--user 1000`).
