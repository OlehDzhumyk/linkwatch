---
screen: MAP
covers.web: src/web/ui/src/site*.ts, src/web/ui/src/measure.ts, src/web/ui/src/points.ts
enter.web: open #map => tab-map
---

# Map

A person sees the plan of the flat with the measurement points, sees what is measured,
and starts a measurement. Layout: [UI-DESIGN.md](../UI-DESIGN.md) §4.3.

## States

Demo: any scenario. The plan needs the demo data fix of [README.md](README.md).

- MAP-plan: buildings, floors, colour by status, availability or drops.
- MAP-nosite: no site file, the map panel is hidden. No demo data.
- MAP-measurements: the running measurement and the plan list.
- MAP-points: the folded "Points table".
- MAP-readonly: control is off. No demo data.

## Scenarios

### Plan of the flat

- MAP-S1 The map colours rooms and points by "Status", "Availability" or "Drops/h", and the legend changes with it.
  by hand: web ccd1d162
- MAP-S2 A tap on a room shows its state and sessions, and "Measure here next" opens the start dialog with that point.
  by hand: web ccd1d162
- MAP-S3 Without a site file there is no map; points are free text.

### Measurements

- MAP-S4 The panel says which point is measured now, since when, and for how long.
  by hand: web ccd1d162
- MAP-S5 The plan says how many points are done and the hours measured of the target.
  by hand: web ccd1d162
- MAP-S6 A tap on a plan entry shows its sessions, and "Open in Sessions" opens the report of one.
  by hand: web ccd1d162
- MAP-S7 When control is off, there is no "Start a measurement" button, and the panel says why.

### Points table

- MAP-S8 The folded "Points table" lists every point with status, measured hours, availability, drops and sessions.
  by hand: web ccd1d162

## Must not happen

- MAP-N1 A point with no measurement shows a number or the colour of a result.
- MAP-N2 A guest reads the name of a building, unit, room or point, or the note of a plan entry. The map and the plan show neutral ids (`building-1/unit-1/room-2`, `place-1`).
  also: rust no_guest_route_gives_an_address_a_mac_an_ssid_a_mac_form_name_or_the_name_of_a_place
