---
id: 0634
title: "The second default server of the speed test refuses plain HTTP"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

`SpeedCfg` has two default addresses (`crates/lw-config/src/config.rs`). The second one, `proof.ovh.net`, answers
301 to HTTPS since at least 2026-12-22, and the speed client refuses HTTPS. So when the first server
does not answer, there is no fallback and no speed result. Found in the spec of task 0232.

## Done when

- [ ] The second default address gives a download over plain HTTP, and the server's own page permits test downloads. The task names the page and the date.
- [ ] A redirect to HTTPS gives an error text that names the reason, and the next address of the list is tried.
- [ ] A test with a local server: the first address answers 301 to HTTPS, the second one gives the bytes.
- [ ] No golden file changes.

## How to check

The test above, red without the change where the code changes; full CI.
