# 0015. A network change splits the session

* Status: accepted
* Date: 2026-12-08

## Context

A session continued within 12 h when point, label, note and measurement settings matched. The
network was not compared. A device moved to another place, or Wi-Fi that joined another known
network, put two networks into one report. The report could then blame the wrong provider.
The analyzer is frozen for 1.0. Design: [target-network.md](../design/target-network.md).

## Decision

One session holds one network. A path that is on another network ends the session.

* "The same network" is one pure rule, `lw_core::target_network::same_target`: SSID, then gateway
  MAC, then gateway IP and subnet. A field with no value never decides.
* At start, a session continues only when no path is on another network.
* During a run, two `Different` reads in a row confirm a change. The run writes a `network_change`
  event, ends the session with the stop reason `network_changed` and opens a new session at once.
* One path on another network splits the whole session. A return to the first network opens a
  third session (owner, 2026-12-08).
* `check` asks the same rules. It holds no rule of its own.

## Consequences

* Good: each verdict reads one network, and the analyzer does not change.
* Bad / cost: a Wi-Fi that changes between networks makes many short sessions. About 10 s of the
  new network stay at the end of the old session. A new router with the same Wi-Fi name starts a
  new session.

## Alternatives considered

* Keep the session and mark the path "off target": the analyzer must then mask ticks.
* Compare the BSSID: it changes on roaming inside one network.
