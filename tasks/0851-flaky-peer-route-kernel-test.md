---
id: 0851
title: "The test that asks the kernel for a route fails sometimes"
status: doing
priority: p2
size: s
depends:
branch: t3/task-0851
---

## Why

`peer_route::tests::the_kernel_answers_a_program_without_rights` (crate `lw-sense`) failed two times on a CI host, in runs of branches that do not touch it (reports of 0628 and 0848), and passed in the next runs. The first time the message was "by an interface of this host: eth0". The cause is not proved. A probable cause is the network of the container. A test that fails without a cause makes a red full CI worthless.

## Done when

- [ ] The cause is named with evidence: the test, the reader of the route, or the container.
- [ ] A defect of the reader is fixed in the reader. A defect of the test: it does not depend on the addresses of the host.
- [ ] 200 runs beside the other tests of the crate pass.

## How to check

`cargo nextest run --locked -p lw-sense --stress-count 200 -E 'test(/peer_route::tests::the_kernel_answers/)'` on both CI hosts, if this nextest has the option; otherwise a loop of runs.
