# Screen map of the web UI (trial format of `ak ui`, agent-kit 0300)

Read from the code at `ccd1d162`; the rows that later changes touch were compared with `bb26adb2`
(task 0855). A `by hand:` line keeps the commit of the look. The code decides what is built. Design and
component rules stay in [UI-DESIGN.md](../UI-DESIGN.md). Demo harness: [ui-demo.md](../ui-demo.md).

**The rule.** A screen is a thing that opens on its own: a view with its own hash, a dialog,
or a page that the server sends. All other things (section, card, banner, empty, error and
stale display) are states of a screen. The frame (header, tabs, banners) is one more screen,
`SHELL`, because it is on all views.

## Screens

| Prefix | Name | Source (`src/web/ui/src/` if no folder) | Reached from | Sign | Doc | Tests |
|---|---|---|---|---|---|---|
| SHELL | Frame: header, menu, tabs, banners | `main.ts`, `cards.ts`, `live.ts`, `system.ts`, `keyless.ts`, `undo.ts`, `home.ts` | every view | `#conn` | [shell.md](shell.md) | `views.mjs`, `scenarios_f.mjs`, `home.mjs`, `undo.mjs`, `access.mjs` |
| NOW | Now | `now.ts`, `first_run.ts`, `topology.ts`, `cards.ts`, `mark.ts` | `#now`, tab; unknown hash | `#tab-now` | [now.md](now.md) | see the file |
| SESSIONS | Sessions | `sessions.ts`, `report.ts`, `events.ts`, `evidence.ts`, `stats.ts`, `timeline*.ts` | `#sessions`, `#sessions/<id>`, tab | `#tab-sessions` | [sessions.md](sessions.md) | `canary.mjs`, `report_*.mjs`, `evidence_load.mjs`, `stats_*.mjs`, `event_kinds.mjs` |
| MAP | Map | `site*.ts`, `measure.ts`, `points.ts` | `#map`, tab, context chip | `#tab-map` | [map.md](map.md) | `evidence_load.mjs` (imports `site.js`) |
| DIAG | Diagnostics | `audit.ts`, `problem.ts`, `wifi.ts`, `spectrum.ts`, `system.ts` | `#diag`, tab | `#tab-diag` | [diag.md](diag.md) | `playbooks.mjs`, `wifi_link.mjs`, `spectrum.mjs`, `guest_rows.mjs` |
| ACCESS | Access | `access*.ts` | `#access`, menu (owner only) | `#tab-access` | [access.md](access.md) | `access.mjs` |
| MEASURE | Start a measurement (dialog) | `measure.ts` | "Switch point" on Now, "Start a measurement" on Map | `#meas-dialog` | [measure.md](measure.md) | `undo.mjs`, `views.mjs` |
| SUPPORT | Support and escalation report (dialog) | `support.ts`, `escalate.ts` | Session report, Compare | `#support-dialog` | [support.md](support.md) | `views.mjs`, `report_paths.mjs` |
| HOME | Home mode (dialog) | `home*.ts` | header badge, menu, offer on Now | `#home-dialog` | [home.md](home.md) | `home.mjs` |
| ACC-REVOKE | Revoke all access (dialog) | `access_keys.ts` | "Revoke all" on Access | `#acc-all-dialog` | [acc-revoke.md](acc-revoke.md) | `access.mjs` |
| SIGNIN | Sign in (server page) | `crates/lw-web/src/signin.rs`, `pairing_pages.rs` | `/signin`, a 401 | not an element id | [signin.md](signin.md) | `signin.mjs`, `signin_tests.rs`, `pairing_route_tests.rs` |
| PAIR | Approve a browser (server page) | `crates/lw-web/src/pairing_pages.rs` | `/pair`, a link or a QR code | not an element id | [pair.md](pair.md) | `pairing_route_tests.rs` |
| DEVICES | Devices of a network (planned) | not built (ADR 0026) | a card in Diagnostics (planned) | none | [devices.md](devices.md) | none |

`*.mjs` files are in `src/web/ui/test/`; `scripts/check-ui.mjs` runs them.

## What was seen (headless browser, demo data, 1440 px dark `en`, 390 px light `uk`)

- With the committed demo data: `SHELL`, `NOW`. `SHELL` menu and `MEASURE` opened by a press.
- **The committed demo data is older than the UI.** `report.json` has no `canary` and
  `scan.json` has no `sightings`. The Session report, the Wi-Fi scan and the map stop with a
  script error. `SESSIONS`, `MAP` and `DIAG` were seen on a copy of the demo with these two
  fields added (the copy also has `control.access`). The copy is not in the repository.
- Later, on the same copy with invented access data: `HOME`, `ACCESS`, `ACC-REVOKE`, `SUPPORT`.
- Not seen: `SIGNIN`, `PAIR`.
- The demo does not serve `/api/home`, access lists, `/api/level`, `/api/stats` and evidence.

## Left out

Tooltips of the "i" marks. Planned: [devices.md](devices.md) and the `not built` rows. Only
three designs are in: device history, CVE check (B0b, B4), platform signals. The accepted next design of
all views, [ui-pass.md](../design/ui-pass.md) (tasks 0805 to 0814), is not in.

## How to add a screen or a row

1. A ready screen: `ak ui template <PREFIX>`; set `screen`, `covers.web`, `enter.web`; add it to the table.
2. Proof: `test:` only for an assert that you read, `by hand:` only for a state that you saw. `also:` is a note.
3. A planned screen or row: `not built: web` and `decision:`; `waits:` only if a document says why;
   `open:` for a question. Front matter for a new screen, each row in a built one. No `covers` yet.
4. When a row is built: add its proof; delete its `not built`, `waits` and `open` lines.
5. A page with many sections: one file, one `###` for each section in page order, one id series
   (see [sessions.md](sessions.md)). A section gets its own file only when it has its own purpose,
   its own hash or anchor, and more than about 8 rows.
