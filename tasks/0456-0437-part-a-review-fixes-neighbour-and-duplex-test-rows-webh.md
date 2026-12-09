---
id: 0456
title: 0437 part A review fixes: neighbour and duplex test rows, webhook docs, redact security alert bodies
status: todo
priority: p2
size: s
depends: 0437
branch:
---

## Why

## Done when

- [ ] 
- [ ] Owned files: 

## How to check


## Why

Review 0437 r1 (.git/handover/review-0437a-opus.md), branch t3/w52-0437a merged with these open.

## Done when

- [ ] f1: a test row: neighbour `up` -> `up` across a gap gives only `gap` (break: `RandomState::new()` salt at rtnl_events/tracker.rs).
- [ ] f4: the duplex test fails when the duplex fix is reverted (make `duplex` a directory).
- [ ] f2: README, docs/FEATURES.md, docs/CONTRACTS.md, lw-config `config.rs` doc, Cargo descriptions, examples/linkwatch.toml: alerts are plain text for ntfy (no generic JSON webhook).
- [ ] f3: security alert bodies carry no MAC or LAN IP (alerts may go through a public ntfy server); state the rule in docs/CONTRACTS.md.
- [ ] f5, f6: decide (RFC 2047 title for non-ASCII; a record when rtnl opens after `not_seen`).

## How to check

Full CI on the CI host; each test row red on the merge commit of 0437 part A.
