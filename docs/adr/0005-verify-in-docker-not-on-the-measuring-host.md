# 0005. Verify in Docker CI, not on the measuring host

* Status: accepted; the place of the builds changed on 2026-12-22 (owner)
* Date: 2026-11-28

## Context

The Mac cannot compile the crate (netlink). Builds were run on `lab`, which also records a live
session; a build there loads the CPU and makes observer incidents in the data we analyse.

## Decision

Builds and tests run on the CI hosts (`ak ci remote`, `ak heavy run --remote`), in `scripts/ci.sh --docker` or in
GitHub CI, never on a host while it records a session. `lab` is a CI host only while it does not record
(HANDOFF.md section 2). A release reaches it as the `.deb` from the GitHub release files, copied over
ssh, never a build on `lab`. No hook blocks builds over `ssh lab`: the owner removed the `guard.sh` hook on 2026-12-06. The rule stays a convention; the Claude Code permission classifier and green CI are the checks.

## Consequences

* Good: clean measurements; the same checks as GitHub CI.
* Bad / cost: Docker on the Mac is slower; parallel agents share its memory.

## Alternatives considered

* A second Linux box for builds: not available now.
