---
id: 0150
title: L13: small items of the review of f7b6fa5..90983be
status: done
priority: p3
size: s
depends: 0146
branch: t3/review-nits-support-headline-perf
---

## Why

Small items. None changes a verdict.

1. Support pack wording: `support_report/mod.rs:376` adds `upstream_problem` to
   `inet_incidents`, and the ISP ask (`i18n/ask.rs::ask_isp_line_sum`) then says "inspect
   access line, CMTS/ONT signal" for a session that has only `upstream_problem`. That is the
   unproven line claim ADR 0009 removes from the headline. Rename the counter
   (`beyond_router`) and, when `line_problem` is 0, use a summary that says "beyond the router
   (line or ISP network)". The rationale says "hit wired Ethernet and Wi-Fi together", but two
   Wi-Fi paths also give the verdict: say "every monitored path".
2. Headline: three `upstream_problem` episodes and one `line_problem` episode give the headline
   "line and internet cannot be told apart", while the same session shows the hop seen down.
   Decide (ADR 0009 addendum) if a session with any `line_problem` episode counts its
   `upstream_problem` episodes before the hop was known as unknown, or not; pin it in
   `verdict/tests.rs::mixed_loses_a_tie_to_a_concrete_layer`.
3. Performance: `analyze/stages/context.rs::other_wifi_notes` does `all.iter().any(...)` for
   every episode and every other Wi-Fi interface: O(episodes²) on a 7-day session with many
   micro-drops and two Wi-Fi paths. Use `windows::overlapping`-style binary search on the
   sorted episode list, as `cross_path::overlap_candidates` does.

Files: `src/support_report/mod.rs`, `src/support_report/i18n/ask.rs`,
`src/support_report/tests.rs`, `src/verdict/mod.rs`, `src/verdict/tests.rs`,
`src/analyze/stages/context.rs`, `docs/adr/0009-unseen-isp-hop-is-upstream-not-line.md`.

## Done when

- [x] Item 1: a pack with only `upstream_problem` incidents has an ISP ask that does not name
      the access line; a test fails without the change. EN and UK texts.
- [x] Item 2: the rule is written in ADR 0009 and pinned by a test.
- [x] Item 3: `other_wifi_notes` does not scan the whole episode list per episode; existing
      tests pass unchanged.
- [x] No golden file changes, or each change is explained with `Golden-change:`.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes.
