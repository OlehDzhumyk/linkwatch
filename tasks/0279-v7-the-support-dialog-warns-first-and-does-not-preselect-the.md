---
id: 0279
title: V7: the support dialog warns first and does not preselect the provider on a Wi-Fi or observer verdict
status: done
priority: p1
size: s
depends: 0268
branch: t3/w8-ui
---

## Why

Item 2 of task 0268 (UI critic, task 0267). It is a UI change, so the owner must approve a mockup
first (coordinator brief template). The Rust pack already sets `readiness.suggested_audience`.
Owner, 2026-12-06 (night run): UI changes need no approval. Keep a mockup and screenshots.

## Done when

- [x] A mockup in `docs/design/` and screenshots that match it.
- [x] With a Wi-Fi or observer verdict the dialog warns first and does not preselect the provider.
- [x] Owned files: src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only. Full CI passes. Compare screenshots with the mockup.

## Result

Mockup `docs/design/support-warn-first.html`; screenshots of the real UI (dist on a mock API,
synthetic data) `support-warn-first-a-wifi.png` and `-b-line.png` match it. The UI reads two Rust
decisions: `readiness.do_not_file_isp_line_ticket` (the redirect of `pack_rules::readiness`) and
the warning code `warn_observer_polluted`; it asks the pack for the provider while no recipient
is chosen, because only that pack carries the redirect. `checkSupportDialog` in
`src/web/ui/test/views.mjs` failed on bcd4940 (4 failures) and passes.
warn-first observer join is a UI rule until task 0376.
