---
id: 0634
title: "The second default server of the speed test refuses plain HTTP"
status: doing
priority: p2
size: s
depends:
branch: t3/task-0634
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

## Result

- New second address: `http://ping.online.net/1000Mo.dat` (1 000 000 000 bytes, plain HTTP, no redirect).
- The operator's page: <http://ping.online.net/> (Online.net by Scaleway), read 2026-12-22: "Download test files
  from this server", with this file in the list. The site has no `robots.txt`.
- Not used: `speedtest.belwue.net` (its page permits test downloads, but its `robots.txt` names the test files);
  `fsn1-speed.hetzner.com` (a HEAD request got an empty reply).

## How to check

The test above, red without the change where the code changes; full CI.
