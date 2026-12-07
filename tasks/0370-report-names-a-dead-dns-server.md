---
id: 0370
title: "The report names a dead DNS server among working ones"
status: blocked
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

## Blocked (stack w8-ui, 2026-12-07)

The analyzer `Report` has no per-server DNS counts, and nothing in the files of this stack sees the
samples: `detect.rs` reads only the `Report`; `SessionResult` carries no records. The counts need
files of stack w8-analyze: an accumulator in `analyze/accs.rs` or `analyze/ingest*` (the samples
with `ProbeResult::server`) and a field on `Report` (`analyze/mod.rs`). Then `detect.rs` emits the
finding and `dns_servers.rs` gets the rows.

Rule (for the code step):

1. Per server, over all paths of the session: queries and answers (samples with `dns.server`).
2. A server is named (`f_dns_server_dead`, args `server`, `n`) when it got at least
   `MIN_DNS_SERVER_QUERIES` queries (10: at one query in 5 ticks and two servers, about 100 s of
   asking, so one lost reply cannot name a server) and answered none, while another server
   answered at least one query in the same session.
3. A server dead only for part of the session (it answered at least once) is not named: the
   finding says "failed every query". That case stays on the 0313 list ("a server that fails
   only part of the time while another answers").
4. The finding never changes the verdict, the episodes, the incidents or the alerts (it is a
   `detect.rs` finding, read after the headline).

Rows for `crates/lw-session/src/tests/dns_servers.rs`: one of two dead all session (named, verdict
`AllOk`, no episode); dead for 200 of 600 s (not named); no server dead (no finding); both dead for
200 s (each answered outside the 200 s, so none is named; verdict `Dns`); a server with
9 queries, all failed (not named). Strings: `m.f_dns_server_dead` in `locale_en.ts`/`locale_uk.ts`.
