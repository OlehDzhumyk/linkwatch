---
id: 0875
title: "A strict pack hides the names of the site plan: building, room and point"
status: todo
priority: p2
size: s
depends: 0763
branch:
---

## Why

Review of the risky paths (gemini-4-neon, 2026-12-26), finding 6. The strict level knows only the full id of the point (`B1/U1/Kitchen`). A note or a router log line with "Kitchen" or the building name stays readable in the pack for the provider.

## Done when

- [ ] The names of the building, unit, room and point of the site, and the parts of a point id between `/`, are hidden in free text at `strict`, in the pack, the marks and the router log.
- [ ] A name that is a usual word of linkwatch or a number does not damage the text, the times and the addresses (the hard cases of 0763: `crates/lw-support-report/src/tests/default_level/short_names.rs`).
- [ ] From the review of 0763 round 3, f1: the marks of `strip_paths_and_secrets` are not damaged by a name such as `token`.
- [ ] A pack without a site plan is the same as before.

## How to check

A table test, red without the change; the checks of AGENTS.md "Verifying". No golden change.

Files you own: `crates/lw-support-report/src/**`, `docs/SUPPORT-REPORT-DESIGN.md`, `CHANGELOG.md`, `tasks/0875-*.md`
