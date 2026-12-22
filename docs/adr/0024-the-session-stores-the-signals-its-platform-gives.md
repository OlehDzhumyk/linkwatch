# 0024. The session stores the signals that its platform gives

* Status: accepted (tasks 0405, 0626; the owner accepted the design, option a) for D1 to D5, 2026-12-22)
* Date: 2026-12-22

## Context

A Mac or Windows host gives fewer signals than Linux. Today a signal that nobody reads is the same as
"it did not happen". An adapter reset that macOS does not report would become "network", with the
confidence of Linux. The full design is [platform-signals.md](../design/platform-signals.md). This ADR
is about the stored format, which must stay readable after a release.

## Decision

1. `meta.json` gets the optional field `signals` (`SignalSet`): `platform`, the list `given`, and the
   map `missing` from a signal to its reason (`platform`, `not_built`, `permission`, `no_device`,
   `other`).
2. No field means the full Linux set. A Linux session writes no field, so its bytes do not change.
3. A signal is given only when the set says so. A signal in neither list is missing with the reason
   `other`. A signal in both lists is missing with the stored reason. An empty set gives no signal.
4. The event kind `signals` has the same payload. It replaces the set from its own time on, because
   `meta.json` is written once and a permission can change during a session.
5. A reader drops a signal name that it does not know. An unknown platform or reason reads as
   `other`. So a name of a later version never makes a session unreadable.
6. The set holds codes only. The guest view shows it, and the evidence bundle copies it. An unknown
   text does not get through, because the reader keeps no text.
7. Both are new optional data of format version 1. The lines of a limited session will have `v` 2,
   so that versions from 1.0.0 skip them and do not judge them as Linux. The writer and
   `readable(2)` come last (item 7 of the design), after the analysis knows the missing signals.

## Consequences

* Good: a missing signal cannot read as good by mistake, also for a signal that is added later.
* Good: old sessions and Linux sessions read as before.
* Bad / cost: a stored signal name can never change.
* Bad / cost: linkwatch 1.0.0 to 1.1.1 will show no report data for a limited session. Versions before
  1.0.0 do not check `v`: they will read it as a Linux session.

## Alternatives considered

* A list of only the missing signals: an old session cannot name a signal that was added later, so
  that signal would read as given.
* The existing `not_seen` values: they also list only what is missing, and they have no entry for power
  save, throttling or an adapter reset.
* `v` stays 1 for a limited session: every old version would judge a Mac outage with the confidence of
  Linux.
