---
id: 0427
title: Incident evidence bundle: ADR, writer, budget, reader in web UI, CLI and support pack
status: todo
priority: p1
size: l
depends: 0326,0419
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 2, gap G5. Owner 2026-12-08: kernel log + network service journal + raw sample window.
When the verdict is `inconclusive`, a person has no raw facts around the incident in one place.
Day files can go by retention (0326). Model: Opus (format, disk budget, pack privacy).
Kind: feature; ADR first. Split into two branches if one round is not enough: (1) ADR and writer,
(2) readers.

## Done when

- [ ] An ADR (or the 0326 ADR) fixes the bundle format (versioned, additive), window (120 s before, 60 s after; long incidents cut), budget (64 KB target, 5 MB per day, share of the retention budget) and retention.
- [ ] The storage task writes `<session>/evidence/<incident-key>.json.gz` after an incident closes plus 60 s; nothing in the tick loop. Content: sample window, log facts (0423), events, verdict and blinds, "not seen" list; rtnetlink, counters, sentinels and leases when present.
- [ ] Web UI "Evidence" panel in Sessions; `linkwatch evidence <session> [<incident>] [--format text|json]`.
- [ ] Support pack: `admin` gets the bundles; `isp` and `landlord` get a short time line, and from log facts only the template id and the time, also with `--evidence`.
- [ ] Test that fails on master: a pack test plants a bundle whose log fact source text is a known string; the `isp` and `landlord` pack output (all formats) never holds that string and holds the template id.
- [ ] Tests: budget (network-caused bundles kept first), window cut, "not seen" list; no golden change.
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Owned files: crates/lw-store/src/evidence/**, crates/lw-run/src/bundle_task.rs, crates/lw-session/src/evidence.rs, crates/lw-support-report/src/**, crates/lw-web/src/**, src/web/ui/**, src/cli/evidence.rs, docs/adr/**, docs/CONTRACTS.md, tasks/0427-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/event.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**

## How to check

Full CI on the CI host; local golden check; UI check and build; privacy review of a pack.
