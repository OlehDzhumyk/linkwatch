---
id: 0217
title: V4: the support pack headline never blames Wi-Fi without a network-caused Wi-Fi incident (ADR 0002, one headline rule)
status: done
priority: p1
size: s
depends: 0209
branch: t3/support-pack-headline-agreement
---

## Why

Doc audit 2026-12-03 (spot-checked at `crates/lw-support-report/src/lib.rs:479-483,737-752`). The
pack puts five headlines of its own before `verdict::headline`: mismatch, rogue DHCP, wifi_only,
load_only, router_resets. `wifi_symptoms` is true when the worst signal is below -70 dBm or the
retry rate is at least 60 %, even with 0 Wi-Fi incidents, so `wifi_only_fault` can write "drops
occur indoors over Wi-Fi due to walls and corner placement" while the web says "clean". -70 dBm is a
second weak-signal rule; attribution uses -75 dBm. The agreement test (`tests.rs:413-426`) covers
only line, inconclusive and observer.

Fix: `wifi_only_fault` needs at least one network-caused Wi-Fi incident; weak signal or retries
alone become a finding, not a headline; use the shared weak-signal limit. Better: make the five
cases headline codes of `verdict::headline`, so the web and the pack say the same. Extend the
agreement test to all five.

Model: Opus. Kind: behaviour change (EN and natural UK strings).

## Done when

- [x] A session with a healthy cable, 0 Wi-Fi incidents and signal -72 dBm gives the same headline in the pack and on the web; fails on master.
- [x] The agreement test covers the five pack-only cases. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0217 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/**`, `crates/lw-core/src/verdict/**`, `src/web/ui/src/locale_*.ts`, `src/web/ui/dist/**`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/done/0217-*.md`.

## Result

- `verdict::Evidence`: other network, changed DHCP server, router resets are headline codes of
  `verdict::headline`; the pack sets "other network" and "Wi-Fi only" (a Wi-Fi-only session
  beside a concurrent cable session) and translates the headline. A changed gateway IP alone is
  no DHCP evidence (owner decision 2026-12-05). The web hero and report take title and tone from
  an evidence headline.
- The pack's Wi-Fi and load-only headlines are gone: those cases get the web sentence
  (`wifi`/`wifi_weak`, `all_ok_load`; one path: `single_load`). A Wi-Fi fault needs a
  network-caused incident of a Wi-Fi path.
- Left: `verdict::limits::WEAK_SIGNAL_DBM` and `analyze::attribution::limits::WEAK_SIGNAL_DBM`
  have the same value but are two constants; the second is private to its module (file not
  owned by this task). `tools/size-baseline.json` can lock the smaller `build_pack`.
- Follow-ups (review, not now): router resets under `all_ok_observer`/`all_ok_load`; live
  reload on a security event; unused `{n}` of `router_resets`.
