---
id: 0873
title: "A guest sees no raw traffic total and no computer name; the evidence bundle has no raw total"
status: todo
priority: p1
size: s
depends: 0870
branch:
---

## Why

Quality review of 2026-12-26 (range 26c2572c..), S1 and S2. `link.rx_bytes` and `link.tx_bytes` are totals since the interface started. The bundle and the guest view keep them, although 0667 and 0685 remove the same numbers from the station record.
A guest also reads the computer name (`SessionEntry.host`, `SessionRow.host`), which is often the name of a person. The strict pack, which a guest gets, writes `[host]` for the same name.
Decision of the coordinator (2026-12-26, the owner can change it): a guest gets a neutral name for each host, as 0840 does for the points. An owner sees the real name as before.

## Done when

- [ ] The bundle and the guest copy have no `rx_bytes` and `tx_bytes` of a link: absent, not 0. Samples and `link_change` (`from`, `to`). `rx_delta` and `tx_delta` stay.
- [ ] The files of a session on the disk do not change. An owner's API answer does not change.
- [ ] Each guest route gives a neutral host name; two hosts stay two different names in one answer, and the comparison still works. The label of a session without a point has no host name. `host_id` for a guest: absent, or a value that cannot be compared with other data.
- [ ] A test goes over all guest routes with a host name that is easy to find, and is red on the base.
- [ ] Second review (gemini-4-neon, findings 5, 7, 9): the host name is also hidden in free text (`GuestNames`), in `/api/status`, `/api/compare` and `label`; the `host` part of `/api/status` goes through the same filter as `/api/live` (`strip_host`).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-store/src/evidence/**`, `crates/lw-web/src/api/**`, `crates/lw-web/src/guest_tests.rs`, `crates/lw-web/src/guest_trace_tests.rs`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**`, `docs/design/access-model.md`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0873-*.md`
