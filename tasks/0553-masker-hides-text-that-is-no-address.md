---
id: 0553
title: The IP masker must not hide text that is no address (core::cell)
status: done
priority: p2
size: s
depends: 0552
branch: t3/task-0553
---

## Why

Report 0552: `lw_model::mask_text` turns `core::cell::BorrowError` into `cor[hidden]ll::BorrowError` because `e::ce` parses as an IPv6 address. The error reaches the guest view, push messages and the strict support pack. It hides more than it must (a wrong "hidden" text, not a leak). It also blocks item 5 of task 0552 (panic scrub through `mask_text`).

## Done when

- [x] An IPv6 candidate inside a word (an alphanumeric byte before or after the run) is not masked, unless the run is a full address with its own separators. Table rows in `crates/lw-model/src/redact_tests.rs`: `core::cell::BorrowError` stays; `ip 2001:db8::1 end` and `[2001:db8::1]:80` stay masked; the existing rows still pass for every audience. No leak: each old masked row stays masked.
- [x] The panic and error text scrub in `crates/lw-run/src/log/panic.rs` calls `lw_model::mask_text(.., Audience::Guest)`; `is_address` and `address_span` are deleted. Rows `192.0.2.1-192.0.2.9`, `cafe:192.0.2.1`, `192.0.2.1-eth0`, `ip:192.0.2.1`, `[192.0.2.1]` in `a_panic_line_holds_no_address`.
- [x] Owned files: `crates/lw-model/src/redact_ip.rs`, `crates/lw-model/src/redact_tests.rs`, `crates/lw-run/src/log/panic.rs`, `crates/lw-run/src/log/tests.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. No golden change. Model: Opus (privacy path; every row of the masker table must hold).
