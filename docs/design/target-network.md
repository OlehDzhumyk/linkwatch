# 0442: the target network (design)

Status: built (ADR 0015, task 0442). Task: `tasks/done/0442-target-network.md`.
Contract: §3 to §8. History: §2 and §9 to §11.
Base: a2d18bd. Analyzer frozen: no new `Verdict`, cause or `Attribution` value. All addresses,
MACs and names below are placeholders.

## 1. Result in short

1. Each path gets a **target**: the network it measures at session start (gateway MAC, gateway
   IP, subnet, and the SSID for Wi-Fi). The target is stored in `meta.json`.
2. A start continues a session only when no path is on a *different* network (section 4).
3. A path that moves to a different network during a run ends the session. The run opens a new
   session at once. Each session holds one network, so no report mixes two (section 5).
4. `check` names the target of each path and says whether a start continues or opens (section 6).
5. One pure rule decides "same network": `lw-core/src/target_network.rs`. The start rule and the
   run-time watch both call it.

## 2. Facts in the code today

This is the state before the build (base a2d18bd). Task 0442 then built the watch of a change during a run
(`crates/lw-run/src/target_watch.rs`, event `network_change`).

- Continue rule: `crates/lw-run/src/session_choice.rs:37-72`. It compares point, label, note,
  `MEASUREMENT_KEYS` and a 12 h window (`CONTINUE_WITHIN_S`). It does not compare the network.
- `initial_fingerprint` (`session_choice.rs:75`) runs *after* `choose_session`
  (`session_run.rs:99-100`). It makes one fingerprint for the whole host: the first wired path
  with an address gives gateway, MAC and subnet; Wi-Fi gives only BSSIDs. It is not per path.
- During a run, `security_loop` (`background.rs:8-55`, every 5 s) and `wifi_tasks.rs:32` only
  *fill* empty fields of the fingerprint (`fp.x.is_none()`) and add BSSIDs. The loader
  (`lw-session/src/lib.rs:136`, `merge_fingerprint`) also keeps the first value. So a change of
  network during a run is never recorded as a change today.
- `security_loop` already reads per path, every 5 s: gateway IP (`link::read`), gateway MAC
  (`link::arp_mac`), subnet. `nl.station` gives SSID and BSSID (`WifiStation.ssid`).
- `RtnlEvent.gateway_mac_hash` uses a random key per listener run: it can tell a change inside
  one run, but cannot be compared across a restart. `DhcpLeaseEvent` does not store the own
  address; a renewal is no change (`model/lease.rs:114-116`).
- `compare::match_networks` (`lw-core/src/compare.rs:47`) compares two whole sessions. It
  answers a different question (two observers or two sessions) and is pinned by compare tests.
  It stays as it is in 0442 (section 8, decision D9).

## 3. "The same network": one path, start target A against now B

The rule `same_target(a, b) -> TargetMatch` with `Same`, `Different`, `Unknown`. It reads the
fields in this order and stops at the first that decides:

1. Wi-Fi only: SSID known on both sides and not equal: `Different`.
2. Gateway MAC known on both: equal: `Same`; not equal: `Different`.
3. Gateway IP and subnet known on both: both equal: `Same`; one not equal: `Different`.
4. Else `Unknown`. `Unknown` never splits and never blocks a continue.

BSSID is not in the rule: it changes on roaming. A field known now and empty in the target
*fills* the target (as `security_loop` does now). A fill is not a change.

| # | Case | What changes | Rule step | Result | Effect |
|---|------|--------------|-----------|--------|--------|
| T1 | DHCP renewal | lease times; maybe own address in the same subnet | 2 (MAC equal) | Same | none |
| T2 | DHCP gives another subnet from the same router | subnet | 2 (MAC equal) | Same | none; a `dhcp_lease` event already names it |
| T3 | Roaming between access points of one network | BSSID; SSID and gateway MAC equal | 2 | Same | none |
| T4 | Mesh node or extender, same router behind it | BSSID; gateway MAC is the router's | 2 | Same | none |
| T5 | Router replaced, same SSID and subnet kept | gateway MAC | 2 | Different | split (owner Q2) |
| T6 | Device moved to another place (another network) | SSID or MAC or subnet | 1 or 2 | Different | restart: new session; live: split |
| T7 | Wi-Fi joins another known network | SSID (and MAC) | 1 | Different | split |
| T8 | Guest SSID of the same router | SSID; gateway MAC can be equal | 1 | Different | split |
| T9 | Ethernet stays, Wi-Fi changes network | Wi-Fi path only | 1 or 2 on `wlo1` | Different on one path | split of the whole session (owner Q1) |
| T10 | VPN up on the host | default route of the host goes to a tunnel; per-path gateway, MAC, subnet stay | 2 | Same | none; `check` warns (section 6) |
| T11 | Gateway MAC unknown at start (ARP empty, no carrier, Wi-Fi joins later) | MAC becomes known | fill | Unknown, then fill | none; the watch compares only after a fill |
| T12 | Gateway MAC unknown on both sides, IP and subnet equal | none | 3 | Same | none (weak; `check` says "MAC not yet known") |
| T13 | Same gateway IP and subnet, different router, MAC unknown at start | none seen | 3 | Same | not detected until the MAC fills; then 2 gives Different and splits |
| T14 | Path down (no carrier, no address) | no fields | 4 | Unknown | none; the outage is measured as today |
| T15 | Wi-Fi with a hidden SSID | SSID empty | 2 or 3 | by MAC or IP | as the row it matches |
| T16 | Path back on network A after a split to B | target of the B session | 1 or 2 | Different | split again: a third session (owner Q3) |

## 4. Start rule (new session or continue)

1. Read the targets of all paths first (move `initial_fingerprint` and the new target read in
   front of `choose_session` in `open_store`).
2. Keep the current conditions (point, label, note, measurement keys, 12 h or unfinished).
3. Add one: for each path in both the stored `meta.targets` and the current targets,
   `same_target` is not `Different`.
4. A stored meta without `targets` (all sessions before 0442) gives `Unknown`: the session
   continues as today. An upgrade does not split a night.
5. When the rule opens a new session for the network only, the run writes one `Note` in the new
   session ("network differs from session <id>: path wlo1, SSID") and logs it.

## 5. Change during a run

**Record.** A new task `target_watch` (in `lw-run`) takes the observation of each path from the
5 s `security_loop` read and from the Wi-Fi station poll. A pure state machine `TargetWatch`
holds the target per path and counts `Different` reads in a row.

**Confirm.** `CONFIRM_READS = 2` reads in a row (`limits`: one read can come from a half-done
DHCP or a stale ARP entry; two reads at 5 s put the split at most ~10 s after the change). An
`Unknown` read resets nothing and counts nothing (a path down is an outage, not a change).

**Mark.** On confirm the run writes a new event `network_change` (`EventKind::NetworkChange
{ iface, step }`; `step` names the rule step that decided: `ssid`, `gateway_mac`,
`gateway_ip_subnet`). Then the session ends with `SessionEnd::NetworkChanged`: its `stop` event has
the reason `network_changed` (`summary.json` has no reason field). The run loop opens a new session at once with
`new_session = true` and the same point, label and note. The new session writes a `Note` with
the id of the session before.

**How the report avoids mixing.** Each session holds one network, so each verdict reads one
network. No analyzer change. The old session's report names its end: "The session ended: path
wlo1 joined another network at 2026-12-08 14:02 UTC+02:00" (new `Msg` code, from the
`network_change` and `stop` events).
Known limit: up to ~10 s of the new network (and the outage of the switch itself) stay at the
tail of the old session. The outage is real (the path lost its link) and the line names the cause.

**Per path.** One path on a different network splits the whole session (T9). Reason: the
product compares Wi-Fi and Ethernet at the same second to the same gateway; with two networks a
"Wi-Fi only" or "both down" result means nothing. Not chosen: keep the session and mark the Wi-Fi
path "off target". That needs the analyzer to drop or mask ticks, and the analyzer is frozen.

**Flapping.** No limit in 0442. Each split is a short session; the report of each names it.
`check` and INSTALL tell the person to keep auto-connect on for the target Wi-Fi only.

## 6. Check output

New item `target network` (code `target_network`) in a new file `lw-check/src/preflight_target.rs`.
One line per path, from the same read as the run:

```
OK   target network   eth0: gateway 192.0.2.1, MAC known, subnet 192.0.2.0/24
OK   target network   wlo1: Wi-Fi "<network>", gateway 192.0.2.1, MAC known, subnet 192.0.2.0/24
OK   target network   the next start continues session 20261208T010203Z (same network); this
                      assumes a start with no --point, --label or --new-session
WARN target network   the next start opens a new session: wlo1 is on another network than
                      session 20261208T010203Z (SSID differs); this assumes a start with no
                      --point, --label or --new-session
WARN target network   wlo1 and eth0 reach different gateways: the paths do not measure one network
WARN target network   the default route of the host goes through tun0 (VPN): probes stay on
                      each path; switch the VPN off for a clean night
INFO target network   wlo1: gateway 192.0.2.1, gateway MAC not yet known, subnet 192.0.2.0/24
```

The "different gateways" line uses `same_target` between paths (no new rule). The VPN line asks the
VPN sentinel of the run (`vpn_active`); it is a check line only, no event. The line about the next
start asks the start rule itself (`lw_run::next_start`), for a start with no command line option.

## 7. Privacy

- `meta.json` stores the targets in clear: gateway IP, gateway MAC, subnet, SSID. The session
  files already store the SSID (`wifi` lines) and the gateway MAC (`network`). They stay local.
- Support pack: Standard keeps the SSID; Strict masks it with the existing `[hidden-ssid]` rule
  (`lw-support-report/src/redact/ssid.rs`) and the MAC rule (`redact/mac.rs`). The target is
  serialised with the key `ssid`, so the existing JSON form `"ssid":"..."` matches. The new
  `network_change` event stores no value: only the iface and the rule step.
- Fixtures and tests use placeholders only (`192.0.2.0/24`, `02:00:00:00:00:01`, `TestNet`).
  No golden file changes: the new fields are absent when empty (`skip_serializing_if`).

## 8. Decisions

- D1: The target is per path, not per host.
- D2: SSID decides first (Wi-Fi), then gateway MAC, then gateway IP + subnet. BSSID never decides.
- D3: `Unknown` never splits and never blocks a continue.
- D4: A fill of an empty field is not a change.
- D5: A confirmed change on any path ends the session; the run opens a new one at once.
- D6: Confirm after 2 reads in a row at 5 s.
- D7: New event `network_change` and new close reason `network_changed`; no new verdict.
- D8: Old sessions without `targets` continue as today.
- D9: `compare::match_networks` stays; a merge with `same_target` is a later task (it changes
  compare results; task 0761, todo).

## 9. Owner questions

1. **Q1** Ethernet stays and Wi-Fi changes network (T9): split the whole session, or keep it?
   Recommended: split. Reason: the two-path comparison is the product; keeping it needs analyzer
   changes, and the analyzer is frozen.
2. **Q2** Router replaced with the same SSID and subnet (T5): a new network?
   Recommended: yes, new session. Reason: the router is a layer under test; old and new device
   evidence must not mix.
3. **Q3** The path returns to network A after a split to B (T16): continue the A session?
   Recommended: no, a new session. Reason: one session stays one time range; the continue rule
   reads only the newest session.

## 10. Tests

| Layer | Test | Fails when |
|---|---|---|
| lw-core | table test of `same_target`, one row per T1-T16 | a row gives another result |
| lw-run | `TargetWatch`: 1 different read no split; 2 split; unknown reads between; fill no change | a flap splits, or a change does not |
| lw-run | `choose_session` table in a temp dir: same target continues; SSID differs opens; meta without `targets` continues; path down continues | a restart on another network continues |
| lw-model / lw-store | `meta.json` with and without `targets` round trip; `network_change` read by an old reader as `Unknown` | an old session stops loading |
| lw-core report | Markdown of a session that ends with `network_changed` names the path and the time | the end is silent |
| lw-support-report | Strict pack with a target SSID gives `[hidden-ssid]`; Standard keeps it | the SSID leaks at Strict |
| lw-check | `preflight_target` items for: same, SSID differs, paths on two gateways, MAC unknown | check does not name the network |
| golden | all `expect*.json` / `snapshot*.json` unchanged | any diff |

## 11. Files and rounds of the code step

Round 1 (model and rule, size s):
- `crates/lw-model/src/model/target.rs` (new): `PathTarget { iface, role, gateway_ip, gateway_mac, subnet, ssid }`, `TargetMatch`, `TargetStep`.
- `crates/lw-model/src/model.rs`: `SessionMeta.targets` (default, skip empty); `EventKind::NetworkChange`.
- `crates/lw-core/src/target_network.rs` (new): `same_target`; `limits` gets `CONFIRM_READS`.
- ts bindings in `src/web/ui/src/api/` (generated by `cargo test`).

Round 2 (run, size s; needs round 1):
- `crates/lw-run/src/session_choice.rs`: target read, start rule step 3.
- `crates/lw-run/src/target_watch.rs` (new): `TargetWatch` and the task.
- `crates/lw-run/src/background.rs`, `wifi_tasks.rs`: send observations to the watch.
- `crates/lw-run/src/lib.rs`, `session_run.rs`: `SessionEnd::NetworkChanged`, reopen loop.

Round 3 (surfaces, size s; needs round 2; parallel files):
- `crates/lw-check/src/preflight_target.rs` (new), `lw-check/src/lib.rs` (one call).
- report end line: `Msg` code in the Markdown session section; `locale_en.ts`, `locale_uk.ts`; UI `dist`.
- `crates/lw-support-report/src/redact/tests.rs`: Strict row for the target.
- `docs/INSTALL.md`: auto-connect on for the target Wi-Fi only; `nmcli connection modify "<other>" connection.autoconnect no`.
- `CHANGELOG.md` Unreleased; ADR "a network change splits the session".

Surfaces: CLI (`check`, report), web (session meta via bindings, end line), live monitor (split),
support pack (Strict). `--no-default-features`: no feature code is touched.
Verify: full CI on the CI host per round; round 2 also `scripts/verify-changed.sh` (session rule).
