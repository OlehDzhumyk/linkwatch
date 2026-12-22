---
id: 0706
title: "Outside JSON that is read into `Value` has no depth limit when `raw_value` is on"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Finding f1 of `reviews/2026-12-22-0619-claude-opus-5-6-r2.md`. `axum` turns on the feature `raw_value` of `serde_json` for the whole program. Then `Value` reads the text under the private key of that feature with a new parser, and each new parser starts the depth limit again (`serde_json` 1.0.157, `src/value/de.rs`). An answer of about 1 MB can end the process with a stack overflow, also during a measurement. Not proved by a run.

Known place on master: the old `lookup_cves` (`crates/lw-router/src/cve.rs`), which task 0620 removes.

## Done when

- [ ] A table of each place that reads data from outside (web request bodies, web answers, router answers, session files, imported files, evidence bundles) into `Value`, or into a type with a `Value` field: who can send it, the size limit, and the correction.
- [ ] Each place that another device or the internet can reach uses types without `Value`, or refuses the private key before the read.
- [ ] A test proves the nested case on one place that stays, with a small stack and few levels.

## How to check

The table in the report; tests; full CI. No golden file changes.
