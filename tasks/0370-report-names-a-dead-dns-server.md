---
id: 0370
title: "The report names a dead DNS server among working ones"
status: doing
priority: p2
size: s
depends: 0311
branch: t3/w8-ui
---

## Why

Task 0311 (stack w7-evidence, 2026-12-07) kept the verdict `AllOk` for one dead server among working
ones and put the case on the "cannot see" list (task 0313). The report still does not name the dead
server. The data is in the samples (`ProbeResult::server`). A new message code needs EN and UK locale
keys, which were owned by stack w7-alerts at that time.

## Done when

- [ ] A finding or note code (for example `f_dns_server_dead`) names the server that failed every
      query while another server answered; it reaches Markdown, support pack and web UI in EN and UK.
- [ ] The verdict stays `AllOk`; no episode, no network incident, no urgent alert (a direct test).
- [ ] A server dead only for part of the session: the rule is written and tested.
- [ ] The 0313 list no longer names the case, or names only what is still not seen.

## How to check

`ak check fast`; full CI; local golden check (no golden change, or each entry explained).
