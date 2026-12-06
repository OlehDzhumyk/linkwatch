---
id: 0319
title: "1.0: 0300 follow-ups: one predicate per one-path rule, one UK caveat text, exact test asserts"
status: todo
priority: p1
size: s
depends: 0300
branch:
---

## Why

Architecture review of the 0300 range (2026-12-06, should; `.git/handover/1-0-arch-review.md`).

## Done when

- [ ] One `Episode` method for "a one-path layer episode" replaces the three checks in
      compare/one_path.rs:38, verdict/one_path.rs:30, incident_rows.rs:82.
- [ ] One named predicate for "dns_down proves the radio carried traffic" (compare/kind.rs:40,
      compare/one_path.rs:38, classify/evidence.rs:46).
- [ ] Exact asserts: analyze/tests/one_path_evidence.rs:230 and classify/tests.rs:442 assert the
      exact verdict (`SinglePath`), not "not internet".
- [ ] One UK caveat constant (i18n/ask.rs:63,66, i18n/headline.rs:91, tests/headline.rs:257);
      `one_path_uk` matches `"single_dns"` explicitly.
- [ ] Decide and test: the JSON API, Markdown and web report rows of a one-path episode show the
      caveat (analyze/mod.rs:92 `#[serde(skip)] one_path` today); `reconcile` gives the same answer
      in the web and CLI report as in the pack (RELEASE-1.0 A5), or the difference is listed in R4.
- [ ] Nits: named value for `isp_known` in compare/one_path.rs:55; `ask_isp_line_rat` enum.

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).
