---
id: 0675
title: "A small HTTP request for each path, off by default"
status: todo
priority: p3
size: m
depends: 0674, 0760
branch:
---

## Why

Ping, TCP and DNS can work while web pages do not load. Only a real HTTP request shows it. No public server was found whose terms allow it, so the user names the server.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), row E6, section 4.3. Owner 2026-12-22: D1 a, off by default; the user names the URL.

## Done when

- [ ] With the default config linkwatch opens no HTTP connection. A test shows it. An update does not change this.
- [ ] The probe runs only with a URL (or `system`) **and** a path in the config. `system` works only when the check of NetworkManager is on.
- [ ] Event `http_probe` with the classes and the stages of section 4.3. Table test: 204, known header, known body, 302, 200 with another body, 511, a cut answer, a slow server, a server that sends without an end.
- [ ] Each limit of section 4.3 has a test: total time, connect time, 16 KiB, no redirect followed.
- [ ] Each wait condition has a test: speed test, scan, metered, other network. The next event has the count of skipped probes.
- [ ] The URL, the text of `expect`, the target of a redirect and the page are in no record, no `meta.json`, no log line, no bundle and no guest view.
- [ ] The socket is bound to the path. No tick waits for the probe.
- [ ] The text in the example config says what the server learns. CHANGELOG has the downgrade note.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] The keys are in a new table `[http_probe]`. `[web]` is the web server and stays as it is.

## How to check

The tests, each red without the change; full CI on the CI host. `--no-default-features` still passes. Bindings are generated.

Files you own: new `crates/lw-speed/src/http_probe.rs`, `crates/lw-speed/src/lib.rs` (only the module line), new `crates/lw-run/src/http_probe_task.rs`, `crates/lw-run/src/lib.rs`, new `crates/lw-model/src/model/http_probe.rs`, `crates/lw-config/src/**`, `testdata/compat/config-keys.txt`, `examples/linkwatch.toml`, `packaging/linkwatch.toml`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0675-*.md`
