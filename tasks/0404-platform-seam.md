---
id: 0404
title: After 1.0: platform seam: lw-sense behind traits, macOS and Windows compile check in CI
status: done
priority: p3
size: m
depends: 0583, 0584, 0585, 0586, 0587, 0588, 0589, 0590, 0591
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. Today `lw-sense` (~4200 lines) and `lw-check` (~1300 lines) read netlink, nl80211, /proc, /sys and use SO_BINDTODEVICE. Put each source (link, wifi, host, counters, clock, lan, probes) behind a trait; Linux stays the only implementation. CI builds the portable crates for `aarch64-apple-darwin` and `x86_64-pc-windows-msvc`. Kind: refactor (no golden change).

Prerequisite found by audit 2026-12 (task 0543, blocked): cut the `lw-store` to `lw-sense` edge (clock functions and the chrony check) as part of the seam; see the Blocked section of `tasks/0543-store-without-sense-audit-2026-12.md`.

Design and split (2026-12-21): `docs/design/platform-seam.md`, tasks 0583-0591. No code in this task: it closes when they are done. The owner decides the three questions of section 10 of the design.

## Decision

Owner, 2026-12-22: a pair of files for each OS (`sys.rs`, `sys_other.rs`), selected at compile time; no new trait for the
one-shot reads. File mode, owner, signals and `sd-notify` stay behind `cfg` in the crate that uses them
(`docs/design/platform-seam.md` §4 and §10).

## State (task 0591, 2026-12-22)

0591 is the last task of the split: 0583-0591 are done. What this closes:

- CI type-checks the workspace (without `lw-tls`) and its tests for `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc` (`scripts/check-portable.sh`), and `cargo deny` checks the dependencies of both.
- The merges of 0583, 0584, 0586-0590, 0592 and 0594 change no file in `testdata/golden`.

What stays open, so the boxes below are not ticked:

- `lw-tls` and the features `cve` and `alerts` are not in the compile check: task 0612.
- `crates/lw-notify/src/local_prefixes.rs` reads `/proc/net/if_inet6` outside `lw-sense`. On another
  system it gives an empty list. It is code behind `alerts`, so the check does not see it.
  The design (section 9) leaves it to 0407 and 0408.

Decision of the coordinator, 2026-12-22: 0404 closes. 0612 is done (native jobs on macOS and Windows runners check `lw-tls`,
`cve` and `alerts`). `local_prefixes.rs` stays the one known exception; 0678 (macOS) and 0680 (Windows) have it.

## Done when

- [x] Every Linux-only call is inside a Linux module of lw-sense or lw-check, with the exception named in "State"; the other crates build for macOS and Windows in CI.
- [x] No golden change; Linux behaviour unchanged.

## How to check

Full CI; for 0407-0411 also a run on the real platform.

