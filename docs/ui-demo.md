# UI demo harness

For developers of the web UI.

See the web UI with no daemon, no network probing and no Rust build. It runs on the Mac.

## Start

1. Build the UI once: `npm ci --ignore-scripts && npm run build` (the harness reads `src/web/ui/dist/`).
2. Run `node scripts/ui-demo.mjs --scenario healthy`.
3. Open the URL that it prints (`http://127.0.0.1:8099/`). Stop it with Ctrl-C.

Options: `--scenario <name>`, `--port <n>` (default 8099), `--lang en|uk`, `--theme auto|light|dark`
(the last two set the browser storage keys before the page loads).
The harness accepts any token. An unknown route answers 404 JSON and is named once on stderr.

## Scenarios

- `healthy`: both paths clean, verdict all OK.
- `wifi-weak-signal-incident`: three Wi-Fi outages, weak signal, cable stable, Wi-Fi verdict.
- `host-fault-inconclusive`: observer faults (throttling, late ticks, power save), one
  inconclusive incident, Observer Trust polluted, no network fault.
- `one-path-only`: Wi-Fi only, no site file, verdict single path.

## Add a scenario

1. Copy a folder in `scripts/ui-demo/data/` to `scripts/ui-demo/data/<new-name>/`.
2. Edit the files. One file is one API view: `status`, `minutes`, `report`, `events`, `sessions`,
   `compare`, `support`, `speed`, `scan`, `site`, `control`, `plan`, `advice`, `router-audit`, `cve`.
3. Follow the types in `src/web/ui/src/api/`. Use invented values only: `192.0.2.x`, `198.51.100.x`,
   `demo-net`. Never copy a real session or a `local-*` fixture.
4. Times are relative to `now` in `status.json`. The harness moves them to the real now.
5. Run it and look at every tab.

## Screenshots

`docs/UI-DESIGN.md` (D9) asks for two sizes:

- 1440 px wide, dark theme: `--theme dark`.
- 390 px wide, light theme: `--theme light`.

Use `--lang uk` for Ukrainian. Take one shot per tab.
