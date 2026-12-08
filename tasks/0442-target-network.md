---
id: 0442
title: target network: record the network at start, a different network starts a new session, check names the measured network
status: blocked
priority: p1
size: s
depends:
branch: t3/w35-0442
---

## Why

A session continues within 12 h when point, label, note and measurement keys match (crates/lw-run/src/session_choice.rs). The network is not compared. A device moved to another place, or Wi-Fi that joins another known network, mixes two networks in one report and can blame the wrong ISP (owner 2026-12-08: before 1.0).

## Done when

- [x] Step 1: a short spec (Opus) with the owner's yes: what "the same network" means (gateway MAC, subnet, SSID or BSSID set; DHCP renewal and roaming are the same network), new session or a marked split, behaviour per path.
- [x] A restart on a different network opens a new session.
- [ ] A change during a run is recorded and the report names it; the verdict does not mix the two networks.
- [x] `check` names the network that is measured (no SSID in support packs at Strict).
- [x] INSTALL: keep auto-connect on for the target Wi-Fi only.
- [ ] Owned files: docs/design/**

## How to check

Set by the spec.

## Owner decisions (2026-12-08)

- Spec docs/design/target-network.md: approved.
- Q1 (T9): Ethernet stays and Wi-Fi joins another network: split the whole session.
- Q2 (T5): a new router with the same SSID and subnet (new gateway MAC) is a new network: new session. So an equal SSID does not end the check: a different gateway MAC still gives `Different`.
- Q3 (T16): a return to network A opens a new session.

## For round 2 (review r1, 2026-12-08)

- Must (f1): mixed gateway IP family with no MAC = Unknown, with a table row.
- f2: the reader parses the gateway MAC as 6 octets; broadcast and placeholder text are unknown.
- f3: the SSID step checks role Wifi, or the doc comment changes.
- f4: the subnet is written as the network address in one normal form.

## Rounds of the code step (spec §11)

- [x] Round 1: model types, `SessionMeta.targets`, `EventKind::NetworkChange`, `same_target`, `CONFIRM_READS`.
- [x] Round 2: start rule and `TargetWatch` in lw-run.
- [ ] Round 3: check, report end line, support pack, INSTALL, ADR. Done: all but the report end line.

## Blocked: the report end line

No code that builds a `Report` reads the `network_change` or `stop` event, so the line needs
`crates/lw-session/src/acc.rs`, which round 3 did not own. Proposed: `Acc` adds one `Msg`
(`f_network_changed`: path, time) to `findings` and `findings_msg`, as it does for a cut stream.
Markdown, the web UI and the support pack then show it; `locale_en.ts` and `locale_uk.ts` get
`m.f_network_changed`. The test loads a synthetic session in `lw-session`.

## For round 3 (review r2, 2026-12-08)

- Spec §5 names the `stop` event with reason `network_changed`; `summary.json` has no reason field (accepted for 1.0).
- Follow-up: a fill during a run is not written back to `meta.json` (narrow: MAC unknown at start, then a router swap with the same IP, subnet and SSID during a stop). After 1.0 unless cheap in round 3.
