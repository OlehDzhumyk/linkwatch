---
id: 0420
title: Alert text with headline and blame (EN, UK) and the same outage alert in the web UI
status: todo
priority: p1
size: m
depends: 
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 6 and 3.2, gap G3. Owner 2026-12-08: alerts go to the web UI and ntfy
only; no digest in alerts (the statistics view is 0429).
`crates/lw-run/src/tick/outage_alert.rs:25` sends "linkwatch outage: wifi_problem": a code,
English only, no blame. The tick has a `LiveVerdict` only; `verdict::headline` needs a `Report`.
Source of the text: one live-only rule in `verdict` (`crates/lw-core/src/verdict/live_only.rs`)
makes the headline from a `LiveVerdict` alone. `Basis::headline` (`crates/lw-core/src/verdict/mod.rs:139`)
uses the same rule for its live part, so the report and the alert say the same words. The web
cache is out of reach (lw-web depends on lw-run) and is not used. Never build a report in the
tick. Model: Sonnet. Kind: feature. First task of the UI chain.

## Done when

- [ ] The outage alert title and body carry the headline sentence and the attribution (network to blame, how sure) in the language of a new optional `[alerts] lang = "en" | "uk"` (additive key, C4).
- [ ] The host-stall alert keeps its rule (names the host, not the network).
- [ ] The web UI shows the same outage alert (banner while open, an entry in the event list), EN and UK.
- [ ] Test that fails on master: a Wi-Fi outage alert with `lang = "uk"` has the Ukrainian text of the live-only headline for that live verdict, not the code `wifi_problem`; `Basis::headline` with the same live verdict gives the same sentence.
- [ ] No analysis in the tick loop: the alert path calls only the live-only rule.
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-run/src/tick/outage_alert.rs, crates/lw-core/src/verdict/live_only.rs, crates/lw-notify/src/**, crates/lw-web/src/**, src/web/ui/**, tasks/0420-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; UI check and build.
