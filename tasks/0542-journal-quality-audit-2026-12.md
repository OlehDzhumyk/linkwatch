---
id: 0542
title: Journal quality: outage lines, no floods, levels, no private addresses
status: done
priority: p2
size: s
depends:
branch:
---

## Why

Audit 2026-12 (Opus and neon agree): the journal has no line for an outage, a verdict change, a clock jump or a host alert. Repeated warnings flood it. Every line has priority info. It prints the ISP hop address and the gateway address (public repo rule 1 applies to shared journal output). Evidence: `.git/handover/audit-2026-12/out-opus-quality.raw` (13, 14), `out-neon-quality.md` (f14, f15).

## Done when

- [x] One journal line each, at the right level, for: outage start and end, verdict change, suspend, clock jump, host alert. Test: a state change logs once.
- [x] "station read failed" and "survey failed" (`crates/lw-run/src/wifi_tasks.rs:141-150`) log once per change of state, then a count. A rule limits repeats.
- [x] The log has no ANSI escape codes under journald. `journalctl -p warning` shows warnings (journald level prefix or a journald layer).
- [x] The ISP hop address, the gateway address and the pairing-code prefix are not in INFO or WARN lines (`crates/lw-run/src/background.rs:203`, `lib.rs:317`, `observer.rs:91`, `hop.rs:40`). They move to DEBUG, as in `resolvers.rs:26`.
      Done in 0546, 0552, 0555, 0556.
- [x] A panic names its cause and the session in the journal.

## How to check

Full CI on the CI host. A test reads the log output of a fixture run and finds no address.

## Evidence (worker)

- Lines: `crates/lw-run/src/log/events.rs` (called from `Ctx::emit`); test `an_outage_gives_one_line_at_its_start_and_one_at_its_end_and_no_line_has_an_address`.
- Repeat rule: `log/repeats.rs`, constant `log::limits::REPEAT_COUNT_EVERY`; tests `a_station_read_that_fails_many_times_...`, `the_repeat_rule_counts_...`.
- Journald: `src/journal_log.rs` (`<N>` prefix, no ANSI); test `each_level_gets_its_priority_...`.
- Panic: `log/panic.rs` hook with session; test `a_panic_line_names_the_cause_...`.
- Open: the pairing-code prefix (`lw-web/src/pairing_routes.rs:254`) and `probe/mod.rs` addresses are in files that task 0542 does not own.
