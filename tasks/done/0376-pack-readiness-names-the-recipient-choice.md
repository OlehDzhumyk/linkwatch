---
id: 0376
title: "The pack readiness says when the user must choose the recipient (no UI rule)"
status: done
priority: p2
size: s
depends: 0279
branch: t3/w85-batch2
---

## Why

Review w8-ui Opus r1 f4 (2026-12-07): `src/web/ui/src/support.ts` `warnFirst` joins
`do_not_file_isp_line_ticket` with the code literal `"warn_observer_polluted"`. That is a UI rule:
`pack_rules::readiness` sets `redirect` and `suggested_audience` only for WifiOnly, LoadOnly and
RogueDhcp, and a rename of the warning code silently turns the warn-first path off.

## Done when

- [x] `pack_rules::readiness` gives one field (name chosen by the agent, for example `choose_recipient`)
      that is true for a Wi-Fi-only, load-only, rogue-DHCP or observer-polluted session; ts-rs binding.
- [x] `support.ts` reads only that field; no warning code literal in the UI.
- [x] A Rust row per case and the existing `checkSupportDialog` cases pass. No golden change, or each
      entry explained (a new readiness field in the pack JSON is a format addition: owner yes first).

## How to check

`ak check fast`; `npm run check && npm run build` (commit dist); full CI.

## Decisions

- Coordinator, 2026-12-10 (owner may revert): add the field (an additive pack JSON field) and name
  it `choose_recipient`; explain each golden entry.
- The field is set only for a pack to the provider, as `redirect`: the dialog asks for that pack
  while no recipient is chosen.

## Result

- `Readiness.choose_recipient` (crates/lw-core/src/pack_rules/readiness.rs): for a pack to the
  provider, true when a local fault redirects it (Wi-Fi only, load only, rogue DHCP) or the host
  was not clean (`any_polluted`). `ReadinessAssessment.choose_recipient` in the pack JSON, ts-rs
  binding, `testdata/compat/api-fields.txt`.
- `support.ts` reads only that field; `warnFirst` and the `"warn_observer_polluted"` literal are gone.
- Golden: only the `json=` hash of 36 `pack-hashes.txt` lines (6 fixtures x 3 audiences x 2
  languages) changes; text, md, html and ask codes are the same.

## Follow-ups
- Arch review 11 f10 (2026-12-07): `support.ts` `renderPack` is 68/80 lines; extract the warnings box first. f1/S6: `warnFirst` and the `"warn_observer_polluted"` literal go with the readiness field.
