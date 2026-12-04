# 0004. Extensions sit behind cargo features and are frozen until the verdict is validated

* Status: accepted
* Date: 2026-11-28

## Context

Router audit, CVE lookup, webhooks, the RF wall model, rogue DHCP and speed tests grew faster than
the core was validated. CVE and webhooks pull in a pre-release TLS stack.

## Decision

`router-audit`, `cve`, `alerts` (and later `site`, `security`, `speed`) are cargo features, on by
default in 0.x. The core never imports an extension. No new extension features until real
nights validate the verdicts. CI builds, lints and tests without features.

## Consequences

* Good: a core build has no TLS stack; extension code cannot leak into rules.
* Bad / cost: `cfg` gates and stub modules (`crates/lw-notify/src/off.rs`) to maintain.

## Alternatives considered

* Delete the extensions: users of 0.x would lose working functions.
