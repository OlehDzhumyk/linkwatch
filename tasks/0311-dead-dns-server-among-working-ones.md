---
id: 0311
title: "1.0 A10: a dead DNS server among working ones is reported, or listed as unknown"
status: doing
priority: p2
size: s
depends:
branch: t3/w7-evidence
---

## Why

docs/RELEASE-1.0.md A10 (review 0303 follow-up). All paths ask the same DNS server in the same
second now. When one of two configured servers is dead and the other answers, the verdict is
`AllOk` and nothing says that one server is dead. A person who uses the dead one on another device
gets no hint.

## Done when

- [ ] A test with two servers, one dead for the whole session: the report names the dead server
      (a finding or a note), or the "cannot see" list (task 0313) names this case. Pick one and
      write why in the Result.
- [ ] The verdict stays `AllOk` (no network blame for a server the paths did not need).

## How to check

`TARGET_VOLUME=lw-target-0311 sh scripts/verify-changed.sh`.

## Result

Pick: the "cannot see" list of task 0313 names this case (it lists "a dead DNS server among
working ones (unless 0311 reports it)"). Why: a finding that names the server needs a new message
code, and every message code needs keys in `src/web/ui/src/locale_en.ts` and `locale_uk.ts`
(`scripts/check-ui.mjs`). Those UI files belong to another stack in this wave (brief w7-evidence),
so the report does not name the dead server yet. The per-server data is in the samples
(`ProbeResult::server`, task 0303), so a later task can add the finding.

The verdict stays `AllOk`: the servers take turns, so a dead one never gives two lost queries in
a row (`limits::DNS_FAILS_TO_COUNT`), and the paths keep their answers from the other server.
Test: `lw-session` `tests::dns_servers` (one server dead all session or part of it: `AllOk`, no
episode, no network incident; both dead: `DnsDown` on both paths, verdict `Dns`), with and without
`--reclassify`. It passes on 93c661e too: the invariant held before; this task adds its guard.
