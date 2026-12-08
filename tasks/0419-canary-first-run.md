---
id: 0419
title: First run: token on first start, linkwatch url, check and baseline card in the web UI
status: todo
priority: p1
size: l
depends: 0418,0270,0420
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 3-5, gap G2.
Today (packaging/linkwatch.toml:8, :19): without `[[interfaces]]` all physical interfaces are
monitored, and the UI listens on `127.0.0.1:8080`. The person writes a web token by hand, starts
the service by hand, and runs a long `check` command. On a headless host the `listen` edit stays;
this task makes it the only edit. No useful sentence comes for hours. Uses the spec of 0270.
Model: Opus (install behaviour, token handling). Kind: feature.

## Done when

- [ ] On the first start without `[web] token`, a token is made (16+ chars of `A-Z a-z 0-9 _ -`), kept in the data dir with mode 0600, never logged in full; a second start reuses it.
- [ ] `linkwatch url` prints the local link with the token, and the LAN link only when `listen` allows it; else it names the `listen` line to change.
- [ ] The service runs the preflight at start; the web UI shows its result in a first-run card with the `fix:` lines.
- [ ] After 15 min the card shows a baseline per path in plain words (EN, UK), from the existing report, no new rule.
- [ ] Test that fails on master: the first start without `[web] token` writes a 0600 token file, and `linkwatch url` prints a link with that token.
- [ ] `packaging/check-deb.sh` and `docs/INSTALL.md` match; security review of the token path.
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: src/main.rs, src/cli/url.rs, crates/lw-run/src/first_run.rs, crates/lw-web/src/**, src/web/ui/**, packaging/**, docs/INSTALL.md, tasks/0419-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; Docker install test of the `.deb`; UI check and build.
