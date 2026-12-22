---
id: 0175
title: Q12: a scaling test in CI over a session with every sample kind
status: blocked
priority: p2
size: m
depends:
branch: t3/task-0175
---

## Why

Class "work grows faster than the session" (task 0158 correct pass, 2026-12-02). Seen 4 times,
each found by a review, none by CI:
- task 0140: `session/cap.rs` parsed every envelope in the counting pass;
- task 0141 item 4: `replace_case_insensitive` was not linear;
- task 0143: `signal_note` and `busy_note` sorted the whole session per episode; the perf test
  `perf-many` had no Wi-Fi samples, so it did not see it;
- task 0150 item 3: `other_wifi_notes` scanned the episode list per episode (quadratic).

The perf tests are `#[ignore]` (`crates/lw-session/src/analysis_tests/perf_tests.rs`): CI never runs them.
Highest level: a test. Wall time on a busy host is flaky (class of task 0173), so the test uses
the pattern of `support_report/redact/tests.rs`: an input so large that a quadratic version
needs minutes, run in a thread with a fixed wait of 1000 times the linear time.
Model: Sonnet. Kind: tests; a defect it finds becomes its own task.

## Done when

- [x] A generated 7-day session: two Wi-Fi paths with signal and busy values, an Ethernet path,
      many micro-drops (episodes), re-opened minutes, and a long note text. Every sample kind the
      analyzer reads is present.
- [ ] `finish` (analysis) runs in a thread; the test waits a fixed time and fails with a message
      naming the stage when it is not done. The input size is chosen so that an O(n^2) stage
      needs more than 100 times the wait.
      Note: open, the last sentence is not possible in 5 s of a debug build. The wait (60 s) and
      the message are there. The old `other_wifi_notes` needs about 60 s of processor time, not
      6000 s. So the test also compares the processor time of a week with that of half a day
      (limit 35 times; linear 11 to 20, the old form 460). The owner decides if this is enough.
- [x] The test fails when `other_wifi_notes` is made quadratic again (show it with a temporary edit; do not commit it).
- [x] The test runs in the normal CI test job, not under `#[ignore]`, and takes under 5 s.
- [ ] Full CI passes. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0175 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-session/src/analysis_tests/**`, `tasks/0175-*.md`.
