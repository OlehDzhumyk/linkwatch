# 0004. Extensions sit behind cargo features

* Status: accepted; the freeze ended on 2026-12-21 (owner). The rest holds.
* Date: 2026-11-28

## Context

Router audit, CVE lookup, webhooks, the RF wall model, rogue DHCP and speed tests grew faster than
the core was validated. CVE and webhooks pull in a pre-release TLS stack.

## Decision

`router-audit`, `cve` and `alerts` are cargo features, on by default. `lw-site`, `lw-security` and
`lw-speed` are crates without a feature. The core never imports an extension. CI builds, lints and tests without features.

## Consequences

* Good: a core build has no TLS stack; extension code cannot leak into rules.
* Bad / cost: `cfg` gates and stub modules (`crates/lw-notify/src/off.rs`) to maintain.

## Alternatives considered

* Delete the extensions: users of 0.x would lose working functions.
