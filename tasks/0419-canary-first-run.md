---
id: 0419
title: First run: start check card and baseline card in the web UI
status: todo
priority: p1
size: m
depends: 0418,0270,0420,0443
branch: t3/w40-0419-spec
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 3-5, gap G2.
Today the token and the address come from `sudo linkwatch web token` (0440, ADR 0014), and
pairing is 0443. Still left: the person runs a long `check` command by hand and sees the result only
in the terminal, and no useful sentence comes for hours. Uses the spec of 0270.
Model: Opus for the spec; Sonnet for the code rounds (spec §5). Kind: feature.

## Done when

Spec: [docs/design/first-run.md](../docs/design/first-run.md) (step 1, waits for the owner's yes).
Old lines: token and `linkwatch url` are replaced by 0440, 0444, 0445 (`web token`, `--qr`) and
0443 (pairing); the map is in the spec §1.

- [ ] Step 1: the spec is written and the owner says yes to it (spec §8).
- [ ] The service runs the start check at start (`check_at_start`, no web port item), with a 60 s time limit and one journal line; the measurement never waits for it or stops for it.
- [ ] `GET /api/status` has `first_run` (spec §3); `POST /api/start-check` re-checks (owner only, one run at a time, one per 30 s).
- [ ] The Now view shows the start check card in the hero, below the next step, above Details, with the readiness level, the top action and every `fix:` line; EN and UK.
- [ ] From 15 min after the start the card shows one line per path from the existing report (EN, UK); a path with no data says so. No new rule, threshold, `Verdict`, cause or `Attribution`.
- [ ] Tests of spec §6; rows 1 and 6 fail on master.
- [ ] `docs/INSTALL.md` §5-6 names the card; `docs/design/first-screen.md` §5 points to the spec.
- [ ] Web UI chain (design 4.1): not parallel with another UI task (0443 step 3 included); `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Round 1 starts after 0443 step 2 merges (spec §5).
- [ ] Shared files are append-only: add lines, never change or move other lines: `crates/lw-check/src/lib.rs`, `src/cli/mod.rs`, `CHANGELOG.md`, `src/web/ui/src/api/**`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: tasks/0419-*.md, docs/design/first-run.md, crates/lw-check/src/start.rs, crates/lw-check/src/lib.rs, src/cli/start_check.rs, src/cli/mod.rs, src/cli/wire.rs, src/main.rs, crates/lw-web/src/start_check.rs, crates/lw-web/src/start_check_tests.rs, crates/lw-web/src/lib.rs, crates/lw-web/src/limits.rs, crates/lw-web/src/api/mod.rs, crates/lw-web/src/api/live.rs, crates/lw-web/src/api/tests/ts_bindings.rs, src/web/ui/**, docs/INSTALL.md, docs/design/first-screen.md, CHANGELOG.md

## How to check

Full CI on the CI host; UI check and build. Manual: start the service on a lab-like host, see the card, fix one WARN line, press "Check again".
