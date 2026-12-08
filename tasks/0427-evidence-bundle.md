---
id: 0427
title: Incident evidence bundle: format, writer, budget, reader in web UI, CLI and support pack
status: todo
priority: p1
size: m
depends: 0326
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 2, gap G5.
When the verdict is `inconclusive`, a person has no raw facts around the incident in one place.
Day files can go by retention (0326). A bundle per incident keeps the window, the events, the
snapshots, and the list of sources that were not seen.
Model: Opus (format, disk budget, pack privacy). Kind: feature; ADR first.

## Done when

- [ ] An ADR (or the 0326 ADR) fixes the bundle format (versioned, additive), window (120 s before, 60 s after; long incidents cut), budget (64 KB target, 5 MB per day, share of the retention budget) and retention.
- [ ] The storage task writes `<session>/evidence/<incident-key>.json.gz` after an incident closes plus 60 s; nothing in the tick loop.
- [ ] Web UI "Evidence" panel in Sessions; `linkwatch evidence <session> [<incident>] [--format text|json]`.
- [ ] Support pack: `admin` gets the bundles; `isp` and `landlord` get a short time line; `--evidence` adds bundles; the existing redaction applies; MACs hashed, LAN addresses as roles.
- [ ] Tests: budget limit (network-caused bundles kept first), window cut, redaction of a pack, "not seen" list; no golden change.
- [ ] Owned files: crates/lw-store/src/**, crates/lw-run/src/**, crates/lw-session/src/**, crates/lw-support-report/src/**, crates/lw-web/src/**, src/web/ui/**, src/cli/**, docs/adr/**, docs/CONTRACTS.md, testdata/compat/**, CHANGELOG.md, tasks/0427-*.md

## How to check

Full CI on the CI host; local golden check; UI check and build (commit dist); privacy review of a pack.
