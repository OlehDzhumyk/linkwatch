---
id: 0218
title: D11: docs match the product after 0213 (doc audit 2026-12-03)
status: done
priority: p2
size: m
depends: 
branch: t3/linkwatch-task-0218
---

## Why

Three read-only audits on 2026-12-03 (master 73c728b). Docs only; no code change except one
packaged default, decided below. The audit reports are summarized here; fix each item.

1. README and docs/FEATURES.md: the UI tabs are Now, Sessions, Map, Diagnostics (not Live, Map &
   Plan, Wi-Fi, System); add `support-report`, `calibrate`, `config`, `--data-dir`, `--reclassify`;
   add `GET /api/support-report`; `[web] view = "open"`; doc list.
2. Packaged config sets `compress_old = false` (`packaging/linkwatch.toml:36`), the docs promise
   compression. Decided (coordinator for the owner): set `compress_old = true` in the packaged
   config (the code default) and keep the docs; say it in CHANGELOG.
3. docs/SUPPORT-REPORT-DESIGN.md:58: the MAC rule is the opposite of the code (the code keeps the
   vendor half). Fix the doc. Also: hourly download test is every 6 h; `SupportLang` is only en/uk
   (remove "any future locale" or add the Rust step to I18N.md); `SupportAsk` field names.
4. docs/DEPLOYMENT-SCENARIOS.md §1: `linkwatch run`, `[web] listen/token/view`, `?token=` then a
   cookie, `/api/live`, the real host allow list; no auto-generated token.
5. docs/ARCHITECTURE.md: §2 problems P1-P8 are solved (say by which step), P9 open; R0-R11 status
   column; §4 status; diagram layers match §3.0 (config, state, extensions); `LoadOpts.max_lines`;
   the time merge lives in `lw-session::by_time`; new paths.
6. docs/ROADMAP.md: RF ray overlay done; axum 0.8 and md-5 0.11 done, netlink-sys open; real
   fixtures are local-only and unlabelled; paths.
7. ADR 0008 (ast-grep gone; size and pattern baselines), ADR 0004 (`crates/lw-notify/src/off.rs`).
8. AGENTS.md: only `router-audit`, `cve`, `alerts` are features; `lw-site`, `lw-security`,
   `lw-speed` are crates; add `lw-config`, `lw-live`, `lw-tls` (keep the byte budget).
9. docs/INCIDENT-ATTRIBUTION.md: header is not a design any more; §3 field names of `IncidentFacts`
   (`OwnTicks`, the `*_near` fields); `Inconclusive` in §6 and the mapping table; limits in
   `attribution/limits.rs`; M8 done; no `can_judge`; M16 in the session-wide list; real E2E ids.
10. docs/FAILURE-SCENARIOS.md: H1-H24; B4 threshold 80 %; B3 wording; B7, B12 tested.
11. docs/HOST-ISOLATION-SCENARIOS.md: mark H2, H5, H6, H12, H22, H24 and the signals never built
    (`tick_slip_ms`, `driver_reset_soft`, external scan listener, AC power) as future; `check --deep`
    takes about 10 s (also README, INSTALL); Trust Score is not read by compare or advice.
12. docs/CONTRACTS.md: axum 0.8 and `{id}` routes; `dns::query_with_answers`; `speed::download`
    with `Opts`; `/api/support-report`; tabs; `off.rs` API; one line per crate without a contract.
13. docs/UI-DESIGN.md §11: built (not a proposal); old options marked historical; paths in D5.
14. docs/I18N.md: 4 steps; `npm run check` enforces EN/UK parity; pack language is Rust.
15. docs/INSTALL.md: `[site] file` for the Map tab; `[web] view = "open"`.

Model: Sonnet. Kind: docs (plus one packaged default).

## Done when

- [x] Each item fixed or written down as not needed, with the reason. `tools/check-doc-paths.py` and full CI pass.

## How to check

`TARGET_VOLUME=lw-target-0218 scripts/ci.sh --docker`.
Files you own: `README.md`, `AGENTS.md`, `docs/**`, `packaging/linkwatch.toml`, `CHANGELOG.md`, `tasks/done/0218-*.md`.

## Result (2026-12-04)

| Item | State |
|---|---|
| 1 to 8, 10 to 15 | Fixed |
| 9 (`docs/INCIDENT-ATTRIBUTION.md`) | **After 0209.** Skipped: task 0209 changes that file now. It is still open. |

Found while checking the claims, and fixed in the same files:

- The web report has no `reclassify` option, although the R1 row promised it (`crates/lw-web/src/api/mod.rs`, `web_load_opts`).
- DEPLOYMENT-SCENARIOS D5a: `.home.arpa` passes the host check (`host_allowed`, `crates/lw-web/src/lib.rs`).
- ROADMAP: the function is `Site::parse`, not `Site::parse_str`; the support pack section repeated the wrong MAC rule of item 3.

