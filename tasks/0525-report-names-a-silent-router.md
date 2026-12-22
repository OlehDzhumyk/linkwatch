---
id: 0525
title: "Report and pack say when the router never answered; the ISP pack leaves out host notes"
status: done
priority: p3
size: s
depends:
branch: t3/task-0295
---

## Why

Journey audit J1 (task 0517, gap G9). Run of the 1.0.0 .deb on 2026-12-13 on a path whose gateway
never answered ICMP: `check` said `FAIL iface ... gateway ...: timeout` (code `gateway_silent`),
but `analyze` said "Monitoring a single path cleanly", the finding showed only `router RTT - ms`,
and the ISP pack (`--audience isp --lang uk`) rated the point "Добре" with no line that the
router layer had no data. Some home routers drop ICMP to themselves; then the router layer of
every outage has no proof (`crates/lw-core/src/classify/evidence.rs`: "The gateway never answers
ICMP: no proof"), and the reader is not told. The same ISP pack listed host notes ("peak
temperature 87 °C", "age deletion waits") under the key findings for the provider.
The analyzer is frozen (owner 2026-12-08): this task adds a limit line, no new cause. Start it
only when the owner lifts the freeze or accepts a text-only change. Model: Sonnet.

## Done when

- [x] When a path had no gateway reply for the whole session (or more than a limit named in
      `limits`), `analyze` Markdown, the support pack and the web report show one limit line in
      EN and natural UK: the router layer of that path is not measured. The headline does not
      say "cleanly".
- [x] The `isp` and `landlord` packs keep observer notes (temperature, retention) out of the key
      findings; the `admin` pack keeps them.
- [x] Tests at the lowest layer: a session with no gateway reply fails when the limit line is
      absent; an `isp` pack with a hot host fails when the temperature line is in key findings.
- [x] Golden diffs, if any, are explained per entry with the `Golden-change` trailer.
      CHANGELOG `Unreleased`.

## Cases (written before the code)

"Limit line" is `sb_gateway_silent` in the session limits: Markdown "Session-wide limits", the
limits of each pack (text, md, html, json; `isp`, `landlord`, `admin`) and the web report list. One rule
gives it: `GatewayReplies::silent`. "Headline" is the same sentence on every surface.

| Case | Limit line | Headline |
|---|---|---|
| One path, no gateway reply, no outage | yes, 0 of n probes | `gateway_silent`, not "cleanly" |
| Two paths, one silent, no outage | yes, for the silent path only | `gateway_silent` names the silent path |
| Gateway answered, but in less than half of the ticks in which the internet answered | yes, k of n | `gateway_silent` |
| Gateway answered in half of those ticks or more | no | as before |
| Gateway lost only while the path was down (a real router or Wi-Fi outage) | no | the layer, as before |
| Silent gateway and network incidents | yes | the layer sentence, as before |
| Silent gateway and inconclusive incidents, or long loss | yes | `inconclusive`, `degraded`, as before |
| Silent gateway and router resets in the telemetry | yes | `router_resets`, as before |
| No gateway at all (no default route), or IPv6 only | no: no probe was sent; `f_no_addr` says it | `nothing_measured`, as before |
| Short session, no reply at all | only from 5 probes: a live session can lose its first ones | `gateway_silent`, or `little_measured`; as before below 5 |
| Short session, some replies | only from 30 probes | as before below 30 |
| Old session without the `gw` field | no: it is not known if a probe was sent | as before |

| Host note | `isp`, `landlord` key findings | `admin` key findings | Markdown, web report |
|---|---|---|---|
| Host temperature (`o_temp`) | no | yes | yes |
| Data retention (`f_retention_*`) | no | yes | yes |
| Notes that limit a conclusion (power save, clock, throttling, CPU, own traffic, excluded incidents) | yes | yes | yes |

## How to check

`cargo test` on the CI host and `scripts/verify-changed.sh` with the local fixtures. Remove the
new line from the Markdown: the test fails.
