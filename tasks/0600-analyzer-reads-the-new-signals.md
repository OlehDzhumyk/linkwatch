---
id: 0600
title: "Analyzer reads the collected signals: power and VPN, external scan and soft reset, Wi-Fi rate, public address"
status: doing
priority: p2
size: l
depends: 0598, 0599
branch: t3/task-0600-1
---

## Why

The collector parts of tasks 0219, 0220, 0223 and 0225 are on master. No analysis reads their data.
The specification stays in those four files (scenarios, limits, surfaces). Read the file of your step first.
Do the four steps in this order, one branch per step. They change the same files, so do not run them in parallel.

**Corrected by the accepted `docs/design/feature-interaction.md` (section 6, X6 and X7, and the table of section 8). It wins over the four old specifications; the boxes below follow it since 2026-12-23:**
no blind M7, no `t_vpn`, no `t_on_battery` (step 2); `t_antenna_imbalance` belongs to 0661, not here (step 3); no `f_cgnat` now (step 4).
Order: step 1, then tasks 0656 and 0659, then step 3, step 2, step 4. Paused by the owner at 6c438ec1 (step 1).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): do NOT build the blind M7, `t_vpn`, `t_on_battery`, `t_antenna_imbalance` and `f_cgnat`: feature-map K20 removed them. `station()` is now in `evidence/redact/wifi.rs`. The H6 line number of HOST-ISOLATION is old: search the row. Step 1 is on the branch `t3/task-0600-1`, not merged.

## Done when

Step 1, spec `tasks/0220-*.md` (external scan, soft driver reset)
- [ ] An outage during a scan of another program has its own evidence text, advice (turn off `bgscan`, lock the BSSID) and Observer Trust reason. Now the text names our own scan.
- [ ] `driver_reset_soft` is a weak suspect with a named limit; `ap_disconnect` contradicts it; a soft sign next to a `driver_reset` is the same reset.
- [ ] Attribution rows for scenarios 1-6 pass; scenarios 1 and 4 fail on master.
- [ ] `docs/HOST-ISOLATION-SCENARIOS.md`: H2 and H6 are done, and the signal table row of H6 (:218) no longer lists the listener as future.

Step 2, spec `tasks/0219-*.md` (power source, VPN)
- [ ] Suspect `PowerChange` with a named limit; rows for scenarios 1 and 2; scenario 1 fails on master.
- [ ] No blind and no trust reason for a VPN: the probes are bound to the interface. `docs/INCIDENT-ATTRIBUTION.md` and H12 say this in one limit line.

Step 3, spec `tasks/0223-*.md` (Wi-Fi station rate)
- [ ] Causes `rate_collapse`, `beacon_loss` and `tx_failures` with named limits; rows for scenarios 1-3; scenario 1 fails on master.
- [ ] Reason classes of a disconnect have tests.
- [ ] The evidence bundle has the new station fields: `station()` (`crates/lw-store/src/evidence/redact.rs:138-156`) has none of them now.

Step 4, spec `tasks/0225-*.md` (public address)
- [ ] Cause `public_addr_change` with named limits; rows for scenarios 1 and 3; scenario 1 fails on master. A change while server 1 is silent can be late, and "twice in a row" can span 5 minutes (0536 f4): the window allows it.
- [ ] No finding `f_cgnat`. `f_double_nat` needs the UPnP source; that waits for the owner (task 0516).

Each step
- [ ] The first reader of `manager` events says that a gap means "maybe lost" and can count a device outside the run (0534 f7). If no step reads them, write that here.
- [ ] Every surface: evidence, cause and trust `Msg` codes, advice, Markdown, support pack in English and natural Ukrainian, web UI, alerts, bindings, `dist`. Golden files do not change, or each entry is explained.
- [ ] Owned files: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `crates/lw-store/src/evidence/redact.rs`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/INCIDENT-ATTRIBUTION.md`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FEATURES.md`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/0600-*.md`

## How to check

Per step: the checks of AGENTS.md "Verifying", then `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.
