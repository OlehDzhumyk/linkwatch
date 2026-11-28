# 0002. Two verdict systems with one headline

* Status: accepted
* Date: 2026-11-28

## Context

`classify::verdict` says *where* the paths broke (Wi-Fi, router, line, ...). The detective
(`analyze::attribution`) says *whether the network is to blame* and how sure it is. Before R8 the
headline used only the first, so observer and inconclusive incidents could set it.

## Decision

The layer verdict names the place; the attribution decides if an incident counts against the
network. One function decides "counts as network-caused", and every count, headline and support
pack uses it. Only `verdict::headline` writes the headline. An `inconclusive` incident is shown
as such and is never sent to an ISP as a fault.

## Consequences

* Good: the web, Markdown and support pack cannot disagree.
* Bad / cost: a new `Verdict` or `Attribution` value must reach every surface (AGENTS.md, Hit every surface).

## Alternatives considered

* One merged enum: it would mix "where" with "how sure" and hide the observer case.
