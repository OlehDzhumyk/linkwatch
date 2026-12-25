---
id: 0706
title: "Outside JSON that is read into `Value` can hold one more level of JSON when `raw_value` is on"
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

`axum` turns on the feature `raw_value` of `serde_json` for the whole program. Then `Value` reads the text under the private key of that feature as more JSON (`serde_json` 1.0.157, `src/value/de.rs`). So the depth and the number of values can be more than those of the outer text.

Not a crash: round 2 of the review of 0619 said that the nesting has no limit. That is wrong for 1.0.157. `src/de.rs:1396` refuses the key inside the inner text ("unsupported nesting of RawValue"), so the depth limit starts again one time only. See `reviews/2026-12-22-0619-claude-opus-5-6-r3.md`.

Known place on master: the old `lookup_cves` (`crates/lw-router/src/cve.rs`), which task 0620 removes.

## Done when

- [ ] A table of each place that reads data from outside (web request bodies, web answers, router answers, session files, imported files, evidence bundles) into `Value`, or into a type with a `Value` field: who can send it, the size limit, and the correction.
- [ ] Each place that another device or the internet can reach uses types without `Value`, or refuses the private key before the read.
- [ ] A test on one place that stays: the text under the private key is not read as JSON.

## How to check

The table in the report; tests; the checks of AGENTS.md "Verifying". No golden file changes.

## Dropped

2026-12-25: moved to 0620
