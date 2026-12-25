---
id: 0851
title: "The test that asks the kernel for a route fails sometimes"
status: done
priority: p2
size: s
depends:
branch: t3/task-0851
---

## Why

`peer_route::tests::the_kernel_answers_a_program_without_rights` (crate `lw-sense`) failed two times on a CI host, in runs of branches that do not touch it (reports of 0628 and 0848), and passed in the next runs. The first time the message was "by an interface of this host: eth0". The cause is not proved. A probable cause is the network of the container. A test that fails without a cause makes a red full CI worthless.

## Done when

- [x] The cause is named with evidence: the test, the reader of the route, or the container.
- [x] A defect of the reader is fixed in the reader. A defect of the test: it does not depend on the addresses of the host.
- [x] 200 runs beside the other tests of the crate pass.

## How to check

`cargo nextest run --locked -p lw-sense --stress-count 200 -E 'test(/peer_route::tests::the_kernel_answers/)'` on both CI hosts, if this nextest has the option; otherwise a loop of runs.

## Result

The defect is in the test. It asked for the route to `own address ^ 3`. For the own address `.252` in a /24 this is `.255`, the broadcast address. The kernel answers with the type "broadcast", so the reader correctly gives None. The CI containers get rising addresses in a /24, so a run sometimes gets `.252`.

Evidence: the old test ran in a network namespace with each own address `.1` to `.254` of a /24. Only `.252` failed, 20 of 20 times, with the reported message. The new test asks only about loopback and passes with each address. The addresses of the containers in the two failed runs are not in the reports.
