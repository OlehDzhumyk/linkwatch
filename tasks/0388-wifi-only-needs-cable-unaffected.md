---
id: 0388
title: Count a Wi-Fi outage as Wi-Fi-only only when the cable session was unaffected at that time (all states)
status: done
priority: p2
size: s
depends:
branch: t3/w13-0388
---

## Why

Review 0375 r2 Opus f1 (should CONFIRMED, traced): `crates/lw-core/src/pack_rules/wifi_only.rs:43` counts a
Wi-Fi outage when a same-network cable was measured at that time, not when the cable stayed up (ADR 0010
rule 4 says "stayed up"). Input: 3 sessions on one gateway. Cable A and Wi-Fi B both have an unproven
one-path wan_down at 1h; C stays up, so the 1h cluster is not SharedOutage. A has a short wan_down alone
at 3h (LocalOnly gives wifi_only_corr). Result: wifi_only_fault and "do NOT file an ISP ticket", but the
cable failed at 1h. The same gap exists for LanDown since 0298.

Kind: behaviour change (support pack). Model: Opus.

## Done when

- [x] A Wi-Fi episode counts only when the cable session was unaffected at that time (e.g. `CompareReport.unaffected`), for every state.
- [x] A row with the 3-session input above gives no Wi-Fi-only fault; fails on the old code.
- [x] Golden diff explained per entry.

## Result

Rule (`pack_rules/wifi_only.rs:is_wifi_only`): a network-caused Wi-Fi outage counts only when no
cable episode of any session that overlaps it is network-caused (`cable_failed_during`). Then a
`wifi_problem` outage counts (analyze or `compare::one_path::reconcile` saw a fine path); any other
one needs one cable span that covers all of it, with no cable episode of that session in it, of any
origin (`cable_stayed_up`), and that can disprove it (`can_disprove`, unchanged). It reads the
episodes, not the cluster kinds. `build_pack` gives the reconciled sessions to
`wifi_only_episodes` (`lw-support-report/src/lib.rs:58-61`).
`faults.rs`: `wifi_failed = (wifi_problem incidents > 0 || wifi_only_corr) && wifi_only_episodes > 0`.
So a `wifi_problem` incident at a time a cable failed gives no fault, and a cable failure at
another time does not undo a real Wi-Fi-only outage (no per-pack `wired_problem` check).

| Case (Wi-Fi outage at 1 h) | Old | New |
|---|---|---|
| Unproven `wan_down`/`isp_down`, same/likely-network cable in another session up all the time | 1 | 1 |
| Same, cable A also failed then (C on Wi-Fi or on a cable) | 1 | 0 |
| Same, unknown or other network | 0 | 0 |
| `lan_down`, cable up all the time | 1 | 1 |
| `lan_down`, cable A also failed then | 1 | 0 |
| One dual-path session, both paths down then | 1 | 0 |
| Cable episode of the host (observer) or of our own load then, no other cable | 1 | 0 |
| Same, another cable up | 1 | 1 |
| Inconclusive cable episode then | 1 | 0 |
| Cable measured for part of the outage only (session starts or ends in it) | 1 | 0 |
| Cable gap in the outage | 0 | 0 |
| Own-session cable for an unproven outage (excluded, 0375 r2) | 0 | 0 |
| `dns_down`; proven `wan_down`/`isp_down` not corrected (`failed_beyond_radio`) | 0 | 0 |
| `wifi_problem` (corrected one-path, or dual-path incident), cable up | 0 (fault from the incident) | 1 |
| `wifi_problem` corrected, cable `lan_down` or `wan_down` not proven then | 0 (fault from the incident) | 0 |
| Pack: proven on A and B, C up (`wifi_problem` + `wired_problem`) | Wi-Fi-only | not Wi-Fi-only |
| Pack: proven on B, cable A `lan_down`/`wan_down` not proven then (r1 f1) | Wi-Fi-only | not Wi-Fi-only |
| Pack: proven on B, cable A proven alone only at 3 h | Wi-Fi-only | Wi-Fi-only |

Decision for an observer cable episode: it is no cable failure (`is_network_caused`), so it does
not stop another cable from showing the Wi-Fi fault; but that cable did not show the network up
then, so it disproves nothing.

Review r1: f1 fixed (rows "proven on Wi-Fi, cable ... not proven" in `ask_words.rs`); f2 fixed (the
reconciled sessions reach `wifi_only_episodes`; the per-pack `wired_problem` check is gone).

Golden diff: none. `golden_sessions_match_expectations` and `the_pack_of_every_golden_session_is_unchanged` pass with no change, local fixtures included (each golden is one session; their Wi-Fi-only results did not change, the cause was not checked per episode).

## Follow-ups

- f3: a cable without link for a part of a Wi-Fi outage makes no episode (task 0318) and the report
  has no times of no-link ticks; the cable span still counts as up then. Needs a no-link span in
  `IfaceReport` (analyze, not owned here).

## How to check

Full CI on the CI host; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.
