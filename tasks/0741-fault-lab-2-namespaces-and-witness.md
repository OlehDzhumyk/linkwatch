---
id: 0741
title: "Fault lab 2: four namespaces, the witness and a healthy run"
status: blocked
priority: p2
size: m
depends:
branch:
---

## Why

The real program must measure a real failure of packets, and no real interface may change.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 3.2 to 3.4, 5 and 7. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] First step, before other work: a short script reports if the target kernel has `veth`, `bridge`, `sch_netem`, `sch_tbf` and `mac80211_hwsim`, and if `tc` accepts `seed`. Write the result into section 6 of the specification. If `sch_netem` is missing, stop and report.
- [ ] `tools/fault-lab/` makes `mon`, `rtr`, `isp` and `net` with `unshare`, not with `ip netns add`. It starts the built linkwatch in `mon` with two paths, or with one.
- [ ] The witness tests each place, writes `before`, `during`, `after` and its own lateness. Test: an injection on the wrong interface gives "invalid". A harness that trusts the exit code of the command is red here.
- [ ] Safety test: a foreign interface that is up in `mon`, or a route out of `net`, stops the harness before the first fault.
- [ ] Safety test: the injection function refuses a namespace that it did not make, also the one of the host.
- [ ] Cleanup test: `kill -9` of the harness during a fault. `ip link`, `ip netns` and the process list of the host are as before within 5 s. A cleanup that is only a shell `trap` is red here.
- [ ] Q0 for 5 min: no incident, both paths `ok`, no late tick. The result names the count of topologies that ran at one time.
- [ ] No name in `mon` (interface, host name, file, config, environment) contains a fault id. Test: the harness searches for them.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No product file changes.
- [ ] No network of the lab uses `192.0.2.0/24`: test N of 0672 asks `192.0.2.1`, and an answer there means "interception".
- [ ] The configuration of linkwatch in the lab names each active feature as on or off, and the report prints this list.

## How to check

By hand in a container without a network (`--network none`, `NET_ADMIN`, as `scripts/verify-linkwatch.sh`) or in a disposable virtual machine. Never on a computer of the owner outside a container. Shell files pass `scripts/check-shell.sh`.

Files you own: `tools/fault-lab/**` without the files of 0740, section 6 of `docs/design/fault-lab.md`, `tasks/0741-*.md`
