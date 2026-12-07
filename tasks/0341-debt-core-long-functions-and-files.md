---
id: 0341
title: "Debt wave: long functions and long files of core and services to zero"
status: doing
priority: p1
size: m
depends:
branch: t3/task-0341-on-base
---

## Why

Owner 2026-12-07: a debt wave after wave 3, before the next 1.0 items. Target: zero entries of
core, state, services and surfaces in `tools/size-baseline.json` (functions over 80 lines) and in
the `file-lines` rule of `ratchet-baseline.toml` (files over 500 lines). Frozen extensions
(`lw-router`, `lw-site`, `lw-notify`, `lw-tls`, `lw-security`, `lw-speed`) keep their entries.
Scope: Rust only. The web UI files (`src/web/ui/src/*.ts`) are task 0345.

## Done when

- [ ] Each function of `tools/size-baseline.json` outside the frozen extensions is at most 80
      lines; its entry is removed. Test functions count (split by table rows, not by copying).
- [ ] Each `file-lines` entry outside the frozen extensions is at most 500 lines (800 for a test
      file); `ak ratchet update` lowers or removes the entry.
- [ ] Pure refactor: no change to any `expect*.json` / `snapshot*.json`, no test renamed without
      `--test-change`, no behaviour change, no CHANGELOG user entry (one "### Internal" line).
- [ ] One concept per new file; no new `pub` beyond what the split needs.
- [ ] If the work is larger than one branch (size M), stop after a green CI with the list of what
      is left; the lead gives the rest to a second branch.

## How to check

`TARGET_VOLUME=lw-target-0341 sh scripts/verify-changed.sh`, then full CI; `git diff --name-only <base>..HEAD -- testdata` is empty.

## Follow-ups
- ADR 0001 debt (arch review 6, f5): the fault rules of the support pack stay in
  `crates/lw-support-report/src/lib.rs` (`FaultRules::judge`: `wifi_only_fault`, `load_only_fault`;
  `readiness`, `readiness_level`, `ruled_out`, and the asks). A separate task moves them to `lw-core`.
