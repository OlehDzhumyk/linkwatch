# Readiness advisor

The advisor tells the user what spoils which conclusion. It does not list every setting.

## Rules

1. Say something only when it changes a conclusion. Every item names the question it spoils
   (for example "Wi-Fi vs router/ISP separation").
2. Show one top action first. Group the other items below it.
3. Every item shows its evidence and its threshold.
4. Never repeat. During a run, report a condition once per session when it starts and once when
   it clears. If it comes back in the same session, stay silent. An item disappears when its
   condition clears.
5. The user can accept a risk: `[advisor] accept = ["no_wired_path"]`. An accepted risk is silent.
   Blocking items cannot be accepted. An unknown code is a config error.

## Phase 1: `linkwatch check`

`check` prints its item lines, then a readiness block. `check::Item.code` is the stable code;
`crates/lw-check/src/readiness.rs` maps codes to rules. Levels: `GO`, `GO WITH CAVEATS`, `NO-GO` (a blocking item
failed). The exit code is unchanged: 1 only when an item is FAIL.

| Code | Spoils | Level |
| --- | --- | --- |
| icmp_permission | every probe | blocking (FAIL) |
| data_dir | recording | blocking (FAIL) |
| wifi_blocked | the Wi-Fi path | blocking (FAIL) |
| no_live_path | every answer (no path gets a reply) | blocking (FAIL) |
| path_isolation | Wi-Fi vs Ethernet separation (rp_filter, ARP flux, path proof) | blocking (FAIL) |
| wifi_not_connected | that path (the OS has joined no Wi-Fi network on it, so it is not measured) | caveat |
| iface_missing | that path (it is not measured) | caveat |
| iface_no_ipv4 | that path (no probe can go out) | caveat |
| no_default_route | that path (it has no gateway to probe) | caveat |
| gateway_silent | the layer verdict of that path | caveat |
| no_wired_path | Wi-Fi vs router/ISP separation | caveat |
| vpn_active | ISP and internet verdicts | caveat |
| target_network | path comparison, the session that you continue (not one network, or a VPN route) | caveat |
| clock_unsynced | cross-device compare, router-log matching | caveat |
| wifi_power_save | latency numbers | caveat |
| bluetooth_24ghz | Wi-Fi latency numbers | caveat |
| timer_jitter | latency numbers (`--deep`) | caveat |
| host_pressure | latency and loss (`--deep`, PSI) | caveat |
| conntrack_full | loss figures | caveat |
| two_net_managers | link-drop causes | caveat |
| random_mac | router device counts, DHCP/ARP stability | caveat |
| clock_loose | tight cross-device alignment | caveat |
| disk_low | run length | caveat |

A path is live when its interface has an IPv4 address and a ping gets a reply through it: from its
gateway, or from one of `[targets] internet`. The gateway is `[targets] gateway`, else the default
route of the interface, as in the run. When the setting differs from the default route, `check`
pings both: a default route that does not answer is a second `gateway_silent` line.

`no_live_path` says that no monitored path is live. It blocks: the run gets no reply to measure.
This also covers a host whose only path is Wi-Fi with no carrier. A failed ICMP permission check
gives `icmp_permission` only. A router that ignores ping, with internet targets that answer, gets
`gateway_silent` only.

`iface_missing`, `iface_no_ipv4`, `no_default_route` and `gateway_silent` are caveats:

- The other paths still measure. A removable adapter can be absent on purpose.
- A missing address or a silent router is often the fault that the run records.
- `gateway_silent` comes from a few pings. Some routers do not answer ping.

`check --deep` gives the same code and level for a silent gateway: its path proof with no reply is
`gateway_silent`, not `path_isolation`. No reply shows nothing about the separation of the paths.
`path_isolation` stays for a part of the replies on another interface, and for `rp_filter` and ARP.
When all replies arrive on another interface, the proof gets none and says `gateway_silent`: it has
no exact probe for that case yet.
A silent gateway gives one item per interface, also with `--deep`.

An Ethernet line keeps these codes. `no_wired_path` is for a host with no monitored Ethernet
interface, and for an Ethernet interface with no carrier when no Ethernet path is live.
A Wi-Fi interface with no carrier has no code of its own.

The start check of the service runs once more 30 s after its first run when a path failed there
(`no_live_path`, or a `FAIL` line of an interface): a path can come up just after the start.

## Phase 2: during a run

The host loop reports two conditions: Wi-Fi power-save turned on (`host_alert wifi_power_save`)
and loss of NTP sync (`host_alert clock_unsynced`). A clear is a `note` that starts with
`advisor: `. When `[alerts]` is enabled, each edge is also sent to the notifier with its own
key (`advisor:<code>:<iface>`).

## Phase 3: after incidents

"Start simple; if the problem stays, raise the level" (design: [design/EVIDENCE-AND-CANARY.md](design/EVIDENCE-AND-CANARY.md)
§7.3). One pure rule, `crates/lw-core/src/advisor/escalate.rs` (`escalate`), reads the blinds of
past incidents (`BlindCause`). It names no cause and changes no verdict.

1. It counts the incidents of the last 7 days that end `inconclusive` with the same blind. At
   least 3 give one suggestion (`limits::MIN_INCIDENTS`, `limits::WINDOW_DAYS`).
2. It suggests only a step that removes that blind, in ladder order: a free physical step first,
   then `diagnose`, then `deep` for 48 h, then a second point or the pack for the router admin.
3. A step that is done (a cable path exists, the level is in force) or accepted is skipped.
4. The evidence of the item is the blind and the start of each counted incident.

| Blind | Steps |
| --- | --- |
| busy channel, weak signal | `no_wired_path`, `escalate_diagnose`, `escalate_deep` |
| power save | `wifi_power_save` |
| observer polluted | `escalate_diagnose` |
| ISP hop unknown | `escalate_deep` |
| clock unsynced, VPN, monitor gap, own traffic, own speed tests | none (their own items tell the fix) |

| Code | Spoils | Level |
| --- | --- | --- |
| escalate_diagnose | the layer of blinded incidents (the journal is not read) | caveat |
| escalate_deep | the layer of blinded incidents (no trace on an incident); after `deep`: a second point or the pack | caveat |

Where it shows. One input (`crates/lw-run/src/escalate_input.rs`) feeds the rule on every surface:
the `outages` of the daily summaries of the window, each with the blinds of its incident
(`DailyOutage.blinds`), the paths and the level in force, and `[advisor] accept`.

- `linkwatch check`: one caveat line in the readiness block, with the evidence and the step.
- The web: the Diagnostics tab, from `GET /api/level` (`escalation`).
- The run: one log line a day at most, each code once per session (`escalate_task.rs`).

Only an `inconclusive` incident counts, and today only a busy channel or a weak signal makes an
incident `inconclusive` (`attribution/blinding.rs`). Other blinds (power save, observer polluted,
ISP hop unknown, clock, monitor gaps) only lower the confidence. So the power save, observer and
ISP hop ladders never fire from real data, and an Ethernet-only host gets no item. The result is
missing advice, never wrong advice.
Scenario playbooks use the same steps: [PLAYBOOKS.md](PLAYBOOKS.md).
