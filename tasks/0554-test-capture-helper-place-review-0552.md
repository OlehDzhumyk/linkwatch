---
id: 0554
title: The test log capture helper lives outside any crate src; one witness rule
status: todo
priority: p3
size: s
depends: 0552
branch:
---

## Why

Review 0552 r1 f3, f4, f6, f7, f10. Tests of `lw-store`, `lw-session` and `lw-sense` read a source file of `lw-run` (`#[path]`), which points the wrong way across layers. `src/cli/test_log.rs` has a second copy of the witness rule.

## Done when

- [ ] The capture helper moves to a neutral place outside any crate `src` (for example `crates/test-support/log_capture.rs`); every user, `lw-run` included, points to it; the header is correct.
- [ ] `src/cli/test_log.rs` takes the helper and keeps only its fmt-writer subscriber.
- [ ] `crates/lw-store/src/session_id.rs` has `pub const STAMP_FORMAT`; the test writes a literal expected stamp for a fixed time. `crates/lw-store/src/evidence/report.rs:75` uses the constant.
- [ ] The doc of the repeat test in `crates/lw-run/src/log/tests.rs:159` does not claim the 86400 s case.
- [ ] `journal_note` in `crates/lw-run/src/session_choice.rs` takes typed fields, not the text of `network_note`; a test row for a note without a network split (review 0552 r2 f2, f3). Add `session_choice.rs` to the owned files.
- [ ] `crates/lw-store/src/lib.rs` stays under 500 lines (split a module group if you add one).
- [ ] Owned files: `crates/lw-run/src/log/capture.rs`, `crates/lw-run/src/log/tests.rs`, `crates/lw-run/src/tests/site_log.rs`, `crates/lw-sense/src/probe/log_tests.rs`, `crates/lw-web/src/pairing_routes/log_tests.rs`, `crates/lw-session/src/evidence/log_tests.rs`, `crates/lw-store/src/retention/log_tests.rs`, `crates/lw-store/src/session_id.rs`, `crates/lw-store/src/evidence/report.rs`, `crates/lw-store/src/lib.rs`, `src/cli/test_log.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. `ak ratchet check`. No golden change.
