---
id: 0497
title: "Collection: watchdog apart from heartbeat_s, no future day file after a clock step, redacted config in meta.json"
status: done
priority: p1
size: m
depends:
branch: t3/task-0497-implementation
---

## Why

Release arch review part B (.git/handover/arch-review-B.md): a valid config makes a restart loop (f1), one clock step forward sends all later data to a future day file that is never closed or deleted (f2), meta.json keeps the config secrets in clear text (f3).
Kind: release fix (arch review 2026-12-10). Model: Opus.

## Done when

- [x] f1: the systemd watchdog is fed from its own fixed timer (named limit, at most WatchdogSec/3), gated as now on the tick loop and the writer alive. Test: `heartbeat_s = 60` still feeds within 30 s.
- [x] f2: a day file of a day after today + 1 is a clock step: the writer closes and compresses it, writes one event (an existing kind if one fits, else an additive variant with compat rows), and continues in today's file; `recover_session` ignores such days for `last_day`. Test: fs_d07 extended with a 30-day step forward then back, and a reopen.
- [x] f3: `SessionMeta.config` stores `config_json(&cfg.redacted())`. Test: a run with planted secrets writes a meta.json without them. CHANGELOG line says old sessions keep the values.

## How to check

Rows fail on master; `FULL=1 ak ci remote` GREEN; golden files unchanged.
