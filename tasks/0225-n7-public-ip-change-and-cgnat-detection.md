---
id: 0225
title: N7: public address change (WAN reconnect) and CGNAT detection as line evidence, without router access
status: done
priority: p2
size: s
depends: 
branch: t3/task-0225a
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "ISP and internet".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
A PPPoE reconnect or a forced WAN renew gives a new public address. Today linkwatch sees it only
when the router reports WAN down over UPnP (IA §9 row 17 is partial). CGNAT is seen only as an
ISP hop in 100.64.0.0/10 (`crates/lw-sense/src/probe/mod.rs`); it is not reported.

1. **Feasibility.** Possible. Without router access: STUN (RFC 8489) to a public STUN server. With
   UPnP (no password; the poller exists): `WANIPConnection:GetExternalIPAddress`. Limits: STUN asks
   a third party (a config list; off when the list is empty, like other targets it is documented);
   a changed address without an outage (a planned daily reconnect between probes) is only a note.
   The public address is personal data: never store it. Store a salted hash (salt kept in
   `meta.json`, so a restarted session compares the same way) and the class.
2. **How.**
   - STUN: new `crates/lw-sense/src/probe/stun.rs`: a 20-byte Binding Request over UDP bound to the
     interface, parse `XOR-MAPPED-ADDRESS`; timeout 1 s; every 5 minutes per path and once right
     after an incident ends.
   - UPnP: one more SOAP action in the router poller (`crates/lw-router/src/lib.rs`), every poll.
   - Record: `Event::PublicAddr { iface, source: stun|upnp, hash, class }`, only on a change.
     Class: `public`, `cgnat` (100.64.0.0/10, RFC 6598), `private` (double NAT: the UPnP WAN address
     is private, or the STUN address differs from the UPnP WAN address).
   - Core rule (`attribution/network.rs`): new independent network cause `public_addr_change` when
     the hash changes in `[start − 60 s, end + 120 s]`; it counts against every suspect, like
     `router_wan_down`. Session finding `f_cgnat` or `f_double_nat`.
   - Capability: none. Cost: one UDP packet pair per 5 minutes per path.
3. **Scenarios.**
   1. PPPoE reconnect (IA §9 row 17, FS A4 related). Setup: the provider drops the PPP session.
      Monitor: both paths lose the internet 25 s; the gateway answers; after recovery the STUN hash
      differs. Rule: cause `public_addr_change`. Result: `network`, high, verdict `line_problem` or
      `upstream_problem`, cause "the provider reconnected your line (new public address)".
      Surfaces: headline cause, support pack ISP ask "N reconnects with a new address at these
      times" (EN and UK; no address shown), Markdown, web, alert.
   2. CGNAT. Monitor: UPnP WAN address class `cgnat`. Result: finding `f_cgnat` and a support pack
      note (port forwarding cannot work; the ISP NAT can drop long idle flows). No incident.
   3. Negative: a laptop observer moves to another network (FS B10). Monitor: gateway MAC change and
      `link_change` before the new hash. Rule: a link or gateway change in the window blocks the
      cause. Result: a note only; no network fault.
   4. Negative: the STUN server does not answer while ICMP works. Result: no data, not an outage
      (like FS C8).
4. **Test plan.** STUN parser tests with the RFC 5769 sample responses (they use documentation
   addresses); a test that the written event JSON has no dotted address; cause rows for scenarios
   1 and 3. Fails on master: a single-path copy of scenario 1 gives `network`, low, with no cause;
   with the new cause it is high.
5. **Core** (independent evidence for line incidents without router access). Order: seventh.

## Done when

- [x] The STUN source gives `PublicAddr` events with a salted hash and a class.
      Evidence (0595): `crates/lw-sense/src/probe/stun.rs`, `crates/lw-run/src/public_addr_task.rs`, `crates/lw-store/src/addr_salt.rs`.
- The UPnP half is an owner item in 0516. Text of the old box: STUN and UPnP sources give `PublicAddr` events with a salted hash and a class; no address is written anywhere (test).
- Moved to 0600: Cause `public_addr_change` with its window as named limits; rows for scenarios 1 and 3 pass; scenario 1 fails on master.
- Moved to 0600: `f_cgnat` and `f_double_nat` findings; golden files do not change.
- Moved to 0600: Every surface: headline cause, Markdown, support pack EN and natural UK, advice, alert, locales, ts-rs bindings, `dist`; INCIDENT-ATTRIBUTION §5a and §9 row 17 updated; docs/FEATURES.md lists the STUN option; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0225 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/probe/{stun,mod}.rs`, `crates/lw-router/src/lib.rs`, `crates/lw-run/src/background.rs`, `crates/lw-config/src/**`, `crates/lw-model/src/model.rs`, `crates/lw-store/src/**` (meta salt only), `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/detect.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{INCIDENT-ATTRIBUTION,FEATURES}.md`, `CHANGELOG.md`, `tasks/0225-*.md`.

## Follow-ups

- Part a (branch `t3/task-0225a`) is collect only: STUN source, `public_addr` event, salt file
  `<session>/addr_salt` (not in `meta.json`: decision of the coordinator, brief 0225a).
- Part b: core rule `public_addr_change`, findings `f_cgnat` and `f_double_nat`, `Msg`, locales,
  support pack, UI words, INCIDENT-ATTRIBUTION §5a and §9 row 17.
- UPnP source (`GetExternalIPAddress` in `lw-router`, a frozen extension): a new
  `PublicAddrSource` value; the class `private` for a private UPnP WAN address (double NAT).
