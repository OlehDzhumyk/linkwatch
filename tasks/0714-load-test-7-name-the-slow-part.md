---
id: 0714
title: "Load test 7: name the slow part, in the report and in `compare`"
status: todo
priority: p3
size: m
depends: 0713, 0635
branch:
---

## Why

The first version says "we cannot tell" where the facts of both ends give an answer.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22).
Specification: section 5.2 (rows 7 to 10), section 10 of that document.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): `analyze/queue_place.rs` comes from 0635, which is not done.

## Done when

- [ ] All rows of the table are one pure function with one table test. `queue_place.rs` (0635) stays the only owner of the queue under internet load.
- [ ] A delay that rises at both ends never gives the Wi-Fi sentence. Two cables and a rise at both ends give no sentence about Wi-Fi. A cable end without a delay reading gives "We cannot tell", not the Wi-Fi sentence.
- [ ] The Wi-Fi row creates no finding, no incident and no advice (test on the report).
- [ ] The report shows the last test in one part: result, delay, slow part, what was not read. A session without a test shows nothing.
- [ ] `compare` with two sessions that have the same test `id` shows it one time. One session alone shows the full result.
- [ ] A test in the agreement table (`crates/lw-session/src/tests/agreement.rs`).
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". The local-Docker check with the private sessions: no report without a test changes.

Files you own: `crates/lw-core/src/analyze/load_place.rs`, `crates/lw-core/src/analyze/markdown/**`, `crates/lw-core/src/compare/**`, `crates/lw-session/src/tests/agreement.rs`, `CHANGELOG.md`, `tasks/0714-*.md`
