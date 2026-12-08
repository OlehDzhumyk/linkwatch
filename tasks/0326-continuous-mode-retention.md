---
id: 0326
title: Continuous mode: old session data is deleted by age or by a storage budget
status: doing
priority: p1
size: m
depends:
branch: t3/w27-0326
---

## Why

Owner decision O3 (2026-12-06): linkwatch must run all the time and watch for incidents
passively, not only for a session of some days. Then a session has no end, and its files and the
analysis memory grow without a limit (the Pi limit is 256 MB, ROADMAP §9). The owner wants a
retention period for deletion, or a window by available memory.

Scenarios:
1. A configured age (for example 30 days): day files older than it are deleted; the report and
   the incident list say from which day the data starts.
2. A storage budget (bytes, or a share of the free disk): the oldest day files go first, and
   never the current day.
3. The analysis of a long-running session reads only the kept window, so its memory stays
   bounded (with 0238, or by the window alone; the design note decides).
4. No retention configured: today's behaviour, unchanged (golden files unchanged).

Open design points (write them as an ADR before code): age or budget or both; per session or
for the whole data dir; what happens to incidents that start before the window; whether
compressed files count at their compressed size; the config keys (adding only, C4).

Model: Opus (design choice, data loss risk). Kind: feature, 1.0 scope (owner O3).

## Done when

- [ ] An ADR fixes the retention rule and the config keys.
- [ ] Tests: age, budget, never the current day, no retention = no deletion; a long synthetic
      session keeps memory under the stated bound.
- [ ] The report names the start of the kept data; CHANGELOG; R4 list updated.
- [ ] (design 0417, 2026-12-08) Daily summaries (availability, outages, blame, worst hours per day) are written and outlive the day files, so the statistics view (0429) covers months; the ADR fixes their format (additive).
- [ ] (design 0417 section 4.1) `crates/lw-config/src/config.rs` is append-only while wave A runs (0420 adds a key): add keys at the end, move no line.
- [ ] (design 0417) The ADR also fixes the evidence bundle budget and retention (0427): bundles count in the budget and outlive day files.
- [ ] Owned files: crates/lw-store/src/**, crates/lw-config/src/**, crates/lw-session/src/**, docs/adr/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/0326-*.md

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI with `ak merge`.
