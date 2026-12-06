---
id: 0319
title: "1.0: 0300 follow-ups: one predicate per one-path rule, one UK caveat text, exact test asserts"
status: done
priority: p1
size: s
depends: 0300
branch: t3/one-path-predicates-task-0319
---

## Why

Architecture review of the 0300 range (2026-12-06, should; `.git/handover/1-0-arch-review.md`).

## Done when

- [x] One `Episode` method for "a one-path layer episode" replaces the three checks in
      compare/one_path.rs:38, verdict/one_path.rs:30, incident_rows.rs:82.
- [x] One named predicate for "dns_down proves the radio carried traffic" (compare/kind.rs:40,
      compare/one_path.rs:38, classify/evidence.rs:46).
- [x] Exact asserts: analyze/tests/one_path_evidence.rs:230 and classify/tests.rs:442 assert the
      exact verdict (`SinglePath`), not "not internet".
- [x] One UK caveat constant (i18n/ask.rs:63,66, i18n/headline.rs:91, tests/headline.rs:257);
      `one_path_uk` matches `"single_dns"` explicitly.
- [x] Decide and test: the JSON API, Markdown and web report rows of a one-path episode show the
      caveat (analyze/mod.rs:92 `#[serde(skip)] one_path` today); `reconcile` gives the same answer
      in the web and CLI report as in the pack (RELEASE-1.0 A5), or the difference is listed in R4.
- [x] Nits: named value for `isp_known` in compare/one_path.rs:55; `ask_isp_line_rat` enum.

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).

## Result (2026-12-06, 1.0 lead thread 4)

- `Episode::is_one_path_layer` (analyze/mod.rs): one path, network-caused, a layer one path can
  prove. The headline, the pack's ISP ask (`&& is_beyond_router`) and `reconcile`
  (`&& !proves_radio_carried_traffic`) call it. No behaviour change: the pack reads only
  network-caused episodes there.
- `Verdict::proves_radio_carried_traffic` (lw-model): used by `provable_by_one_path`,
  `compare::kind` and `compare::one_path`. `classify::one_path_verdict` keeps `PathState::DnsDown`
  (a state, not a verdict) and links the predicate in its doc.
- `i18n::ROUTER_NOT_EXCLUDED_UK`; a catalog test pins it to `hero.one_path` in `locale_uk.ts`.
  `one_path_uk` matches `single_dns`; another code keeps the English text.
- Decision: the surface item (JSON API, Markdown, web rows; `reconcile` in web and CLI) moved to
  0261 (A5). It is a behaviour change with UI, ts-rs and maybe golden edits; this task stays a
  refactor with no golden change.
- Nits: `ISP_HOP_DOES_NOT_DECIDE` in compare/one_path.rs; `i18n::OutagePaths` enum for the ask.

