---
id: 0751
title: "A new field does not compile until the guest view and the evidence bundle decide it"
status: blocked
priority: p1
size: m
depends: 0750
branch:
---

## Why

Architecture review 15 (2026-12-23). Proposal of the coordinator. Blocked: it waits for the owner's yes and for the end of the pause.
`guest_view.rs` promises this in its header, but it is true only for some types. In the bundle, `numbers()` copies each number of a record, and an `other` arm drops a new kind without a word. So a raw total or an address can reach a guest or an export and nobody sees it.

## Done when

- [ ] Guest view: `Sample`, `WifiStation`, `ScanReport`, the router record and the records "as stored" are destructured without `..`. No `(_)` arm for an event with fields.
- [ ] Evidence bundle: no `other` arm; each kind without a rule has its name in the code. `numbers()` takes an explicit list of fields.
- [ ] The bundle has `scan_external`, the state of the IPv6 part without an address, and `not_seen` as codes. `host_ms` stays in task 0702.
- [ ] Test: a value that looks like an address, in each free text or map of these types, reaches neither the guest nor the bundle.
- [ ] Proof in the report: a scratch field in `Sample`, `HostSample`, `RunCounters` and one event kind does not compile in both files. Then it is removed.
- [ ] Each change of the bundle output is listed. CHANGELOG has a line.

## How to check

Full CI on the CI host. Privacy review of the branch (`privacy-auditor`).

Files you own: `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/**`, `crates/lw-store/src/evidence/**`, `CHANGELOG.md`, `tasks/0751-*.md`
