---
id: 0499
title: "Web: connection limit and header timeout; EMFILE is a local error, not a network failure"
status: blocked
priority: p1
size: s
depends:
branch: t3/implement-task-0499
---

## Why

Release arch review part C f3 (PLAUSIBLE, .git/handover/arch-review-C.md): a LAN peer with no credential can hold about 1000 slow connections; probes then get EMFILE, mapped to `socket_failed`, a network failure: an observer fault blamed on the network.
Kind: release fix (arch review 2026-12-10). Model: Opus.

## Done when

- [x] Step 1: confirm by a test or the axum 0.8 source that `axum::serve` has no connection limit and no header timeout; report the fd soft limit of the service unit. If false, stop and report.
- [x] The web listener caps open connections (named limit with a reason) and has a header read timeout.
- [ ] EMFILE and ENFILE map to a local error code that the analysis treats as an observer fault, not a network failure (an existing observer code if one fits).
  Partial: the probes give `fd_limit` (IPv6 counts it as local); the IPv4 tick (lw-run `tick.rs`
  `probed`, not owned) still counts every failed probe as loss.
- [x] `deploy/linkwatch.service` sets `LimitNOFILE` (value with a reason).

## How to check

A test that opens more than the limit gets refused, and the probe error row for EMFILE; `FULL=1 ak ci remote` GREEN.
