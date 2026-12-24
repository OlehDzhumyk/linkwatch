---
id: 0707
title: "A new host alert kind without a Ukrainian text breaks the build"
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

Rest of 0219 (review round 3, f2). `host_alert_uk` in `crates/lw-support-report/src/i18n/catalog.rs` takes a string and ends with `_ => return None`. For a kind without a text, a Ukrainian pack shows the raw code, for example `ac_power_lost`. A test lists the kinds, but a person must remember to extend that list.

`docs/CONTRACTS.md` has the rule: a closed set is an enum, and a `match` on it has no `_ =>`.

## Smallest way

The kind is an enum (`HostAlertKind`), but it reaches the catalog as text: `context.rs` puts `alert.as_str()` into the arguments of the message `c_host`. Do not change `Msg` or the message format.

1. In the catalog, read the text back into `HostAlertKind` (its serde names). `#[serde(other)]` gives `Other` for a name that this version does not know.
2. `host_alert_uk(kind: HostAlertKind) -> &'static str` is a `match` with each variant and no `_ =>`. `Other` has its own text ("інше").

Behaviour: an unknown name in a Ukrainian pack becomes "інше", not the raw code. The English text does not change.

## Done when

- [ ] Adding a variant to `HostAlertKind` and to `as_str` only does not compile: the error names the match in the catalog. Rejects: a solution where a person must extend a list.
- [ ] An unknown name (`future_thing`) gives "інше" in the Ukrainian text. This test fails on the base.
- [ ] Each present kind keeps its Ukrainian text.
- [ ] No golden file changes.

## How to check

Add a variant for a moment, run `cargo check -p lw-support-report`, put the compiler error in the report, remove the variant. Then the tests of `lw-support-report` and the checks of AGENTS.md "Verifying".

Starts only after the pause (owner 2026-12-22).
