---
id: 0376
title: "The pack readiness says when the user must choose the recipient (no UI rule)"
status: todo
priority: p2
size: s
depends: 0279
branch:
---

## Why

Review w8-ui Opus r1 f4 (2026-12-07): `src/web/ui/src/support.ts` `warnFirst` joins
`do_not_file_isp_line_ticket` with the code literal `"warn_observer_polluted"`. That is a UI rule:
`pack_rules::readiness` sets `redirect` and `suggested_audience` only for WifiOnly, LoadOnly and
RogueDhcp, and a rename of the warning code silently turns the warn-first path off.

## Done when

- [ ] `pack_rules::readiness` gives one field (name chosen by the agent, for example `choose_recipient`)
      that is true for a Wi-Fi-only, load-only, rogue-DHCP or observer-polluted session; ts-rs binding.
- [ ] `support.ts` reads only that field; no warning code literal in the UI.
- [ ] A Rust row per case and the existing `checkSupportDialog` cases pass. No golden change, or each
      entry explained (a new readiness field in the pack JSON is a format addition: owner yes first).

## How to check

`ak check fast`; `npm run check && npm run build` (commit dist); full CI.

## Follow-ups
- Arch review 11 f10 (2026-12-07): `support.ts` `renderPack` is 68/80 lines; extract the warnings box first. f1/S6: `warnFirst` and the `"warn_observer_polluted"` literal go with the readiness field.
