---
id: 0648
title: "A placeholder, zero or empty router MAC is missing, not a network"
status: done
priority: p1
size: s
depends: 0640
branch: t3/task-0648
---

## Why

macOS 27 gives each normal program the constant `02:00:00:00:00:00` as the MAC of the router. `compare` takes equal router MACs as the same network, so two different homes would be `same`.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, trap 1 of section 6, task 1 of section 10.

## Done when

- [x] A placeholder, zero, broadcast or empty MAC is missing: never `same` and never `different`. One rule, used by the reader and by `compare`.
- [x] A test with two sessions of different homes with the placeholder; a control with a real MAC.
- [x] Home mode (`crates/lw-core/src/home_network.rs:72`, access without a key) and `shared_wan` use the same rule: with the placeholder the network is `unknown`, never home. A saved home record with the placeholder does not count. Red test first.
- [x] A real locally administered MAC (a mesh or a phone as router) still counts.
- [x] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; full CI.
