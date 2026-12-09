---
id: 0456
title: 0437 part A review fixes: neighbour and duplex test rows, webhook docs, redact security alert bodies
status: done
priority: p2
size: s
depends: 0437
branch: t3/w56-0456
---

## Why

Review 0437 r1 (.git/handover/review-0437a-opus.md), branch t3/w52-0437a merged with these open.

## Done when

- [x] f1: a test row: neighbour `up` -> `up` across a gap gives only `gap` (break: `RandomState::new()` salt at rtnl_events/tracker.rs).
- [x] f4: the duplex test fails when the duplex fix is reverted (make `duplex` a directory).
- [x] f2: README, docs/FEATURES.md, docs/CONTRACTS.md, lw-config `config.rs` doc, Cargo descriptions, examples/linkwatch.toml: alerts are plain text for ntfy (no generic JSON webhook).
- [x] f3: a push has no MAC and no private IPv4 address (`lw-notify/src/redact.rs`, one place for every alert); the rule is in docs/CONTRACTS.md. Public addresses stay.
- [x] f5: a non-ASCII title goes as RFC 2047 base64 words (`lw-notify/src/title.rs`); an ASCII title is unchanged.
- [x] f6: moved to Follow-ups (not in this task).

## How to check

Full CI on the CI host; each test row red on the base code with the breaks of f1 and f4 applied (see the report of the branch).

## Follow-ups

- f6 (nit): after `not_seen`, a later successful open of the rtnl listener writes no record, so a reader cannot see when the blind window ended. It needs a new `RtnlChange` value and a change in `crates/lw-run/src/rtnl_task.rs` (owned by 0434). Make it a task after 0434 merges.
- The text of a quoted SSID in the `evil_twin` detail still goes in the push (`advertising our SSID "..."`). The brief named MAC and private addresses only. Decide whether the push may show an SSID.
- There is no "new device" security detector in the code (only `gateway_mac_change`, `rogue_gateway`, `evil_twin`, `dns_mismatch`); the redaction works on text, so a later detector is covered.
