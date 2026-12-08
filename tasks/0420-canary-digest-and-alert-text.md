---
id: 0420
title: Alert text with headline and blame (EN, UK); daily and weekly digest; Today card
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 6, gap G3.
`crates/lw-run/src/tick/outage_alert.rs` sends "linkwatch outage: wifi_problem": a code, English
only, no blame and no confidence. A canary user also wants a short daily or weekly summary.
Model: Sonnet. Kind: feature.

## Done when

- [ ] The outage alert title and body use `verdict::headline` and the attribution text, in the configured language (EN, UK).
- [ ] New optional `[alerts] digest = "off" | "daily" | "weekly"` (additive key, C4) and a digest time.
- [ ] The digest: availability per day, incidents by blame (network, observer, unknown), worst hour, observer trust; built from the existing report, no new rule.
- [ ] A "Today" card in the web UI shows the same digest; `linkwatch digest [--days N]` prints it.
- [ ] Tests: the digest text for a fixture; no digest when `off`; the alert names the host when the host stalled (existing rule kept).
- [ ] Owned files: crates/lw-run/src/tick/outage_alert.rs, crates/lw-run/src/digest*.rs, crates/lw-notify/src/**, crates/lw-config/src/**, crates/lw-web/src/**, src/web/ui/**, src/cli/**, testdata/compat/**, CHANGELOG.md, tasks/0420-*.md

## How to check

Full CI; UI check and build (commit dist).
