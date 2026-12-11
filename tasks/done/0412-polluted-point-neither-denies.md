---
id: 0412
title: A polluted point that failed neither confirms nor denies (compare and pack)
status: done
priority: p2
size: m
depends: 0400
branch: t3/w21-0412
---

## Why

Owner rule 2026-12-08 (questionnaire 2, task 0399): a polluted observer can neither confirm nor deny. Review 0400 r1 (.git/handover/wave15/0400-opus.md) found two inputs where a polluted point still denies or confirms; both are on base since 0222 (a failed polluted point stays in the incident):
- f2 (compare/kind.rs:62, cause cluster.rs:51): clean A fails, polluted B fails at the same time, clean C stays up -> `partial_overlap`, want `local_only` for A.
- f3 (pack_rules/wifi_only.rs:58): clean A Wi-Fi fails with its own cable up, polluted B's cable fails at the same time -> pack `wifi_only_fault` false; compare can say `shared_outage` (a polluted cable confirms a line fault).
Also: the 0400 test row "three points, polluted B" (crates/lw-support-report/src/tests/wifi_only.rs) checks only the pack; add its compare want here.
Kind: behaviour change (compare and pack rules); can change golden output, explain each entry. Model: Opus (design of the incident rule).

## State table

Rule: a polluted point (Observer Trust `polluted`, 2+ sessions), failed or up, changes no
confirmed incident and no pack answer: each answer is the one without that point. An incident that
only polluted points saw stays `not_confirmed`. Points: A clean Wi-Fi only; B with its own cable
(its Wi-Fi outage is `wifi_problem`); C clean Wi-Fi only, up; D cable only. All outages at 1 h.
Test: crates/lw-support-report/src/tests/wifi_only.rs `compare_and_pack_agree_about_a_polluted_point`.

| Case | Compare kind | Detail | Pack `wifi_only_fault` | Base (if other) |
|------|--------------|--------|------------------------|-----------------|
| A fails, clean B up | `local_only` | only a failed while 1 other observer(s) stayed online | true | |
| A fails, polluted B fails (cable up) | none (one clean point) | - | false | `partial_overlap` "only a polluted observer's wired path..." |
| A fails, clean B fails | `wifi_only_outage` | all 2 active Wi-Fi observers failed on 5 GHz... | true | |
| A up, only polluted B fails | `not_confirmed` | only polluted observer(s) failed... | false | |
| f2: A fails, polluted B fails, C up | `local_only` | only a failed while 1 other observer(s) stayed online | false | `partial_overlap` "2 of 3" |
| f3: clean A (cable up) Wi-Fi fails, polluted D cable fails | none (one clean point) | - | true | `shared_outage`, pack false |
| A up, polluted B and D fail | `not_confirmed` | only polluted observer(s) failed... | false | |
| A fails, polluted B and D fail | none (one clean point) | - | false | `shared_outage` "all 3" |
| A fails, polluted B up | none (0399) | - | false | |
| polluted B alone fails | none (one session) | - | true (one-session pack, 0400) | |

| r1 f1: A fails, polluted B one-path `isp_down` (`line_problem`), C up, same network | `local_only` (A) | only a failed while 1 other observer(s) stayed online | false; no ISP line ask | r1 head: line ask (B counted) |
| polluted B line fails, A and C up | `not_confirmed` | only polluted observer(s) failed... | false; no ISP line ask | line ask (base leak) |
| polluted B line and clean D line fail | none (one clean point) | - | false; line ask (D's own) | |
| polluted B line alone | none (one session) | - | false; line ask | |
| r1 f2: polluted B down 600-4200 s, clean A 10 s at 2400 s, clean C up | `not_confirmed` 600-2398, `local_only` 2400-2410, `not_confirmed` 2412-4200 | - | - | r1 head: only `local_only` (B part dropped) |
| r1 f2 without C | `not_confirmed` 600-2398 and 2412-4200 | - | - | r1 head: nothing |

A polluted episode does not join clean episodes into one incident: clean and polluted episodes
are clustered apart. Only the part of a polluted cluster that lies inside a clean cluster (+- the
clock tolerance) is dropped, also when that clean cluster made no incident; the rest is
`not_confirmed`. With 2+ sessions the pack layer counts and ask times read no episode of a
polluted point (`pack_rules::counted_episodes`). Tests of the r1 f1 rows:
`a_polluted_point_asks_the_provider_for_no_line_ticket` (same file); r1 f2:
`m15_a_clean_blip_hides_only_its_part_of_a_long_polluted_outage` (crates/lw-core/src/compare_tests.rs).

## Done when

- [x] State table (clean or polluted, failed or up, per point) before code; rows f2 and f3 red on base.
- [x] A failed polluted point is left out of `affected` for kind and pack, in one lw-core function.
- [x] Golden diff explained per entry, or none.
- [x] Owned files: crates/lw-core/src/compare/**, crates/lw-core/src/pack_rules/**, crates/lw-core/src/pack_rules.rs, crates/lw-core/src/compare_tests.rs, crates/lw-support-report/src/tests/wifi_only.rs, crates/lw-support-report/src/facts.rs, crates/lw-support-report/src/incident_rows.rs, CHANGELOG.md, tasks/done/0412-polluted-point-neither-denies.md
- [x] Arch 15 f3: compare `Trust::of` and the pack call one function for "polluted" (no second call shape). f4: kind.rs:57 and :78 test the polluted-wire condition once.

## How to check

Full CI; local golden check (verify-changed.sh).

## Result

One lw-core rule: `compare::is_polluted` (compare/trust.rs) decides which points take part;
`Trust::of` and the pack (pack_rules/wifi_only.rs, also `cable_failed_during`) call it in one shape
(arch 15 f3). `cluster::correlate` clusters clean and polluted episodes apart; a confirmed incident
lists, counts and judges only clean points; a polluted cluster that touches a clean one is dropped.
`kind::of` has no polluted-wire case any more (arch 15 f4). `one_path::reconcile` no longer changes
the causes of a polluted point (it is not in `affected`): its numbers stay as measured.

Old tests changed by owner rule 2026-12-08 (questionnaire 2: a polluted observer can neither
confirm nor deny), in crates/lw-core/src/compare_tests.rs:
- `m15_drops_that_only_a_polluted_observer_saw_are_not_confirmed_and_not_ranked`: old want 2
  `shared_outage` and `cf_shared` (polluted kitchen and clean hall share 2 drops); new want 0 shared,
  codes `cf_same_net, cf_window, cf_polluted`. The polluted kitchen confirms no shared outage.
- `m15_a_polluted_point_that_stayed_up_is_no_witness`, renamed
  `m15_a_polluted_point_failed_or_up_is_no_witness`: case "both" (clean a fails, polluted b fails,
  polluted c up): old want `shared_outage`; new want no incident and no `cf_shared`.
- `m15_the_cable_of_a_polluted_observer_names_no_wifi_only_outage`: polluted row (clean a and
  polluted b with cable fail): old want `partial_overlap`; new want no incident.

Golden diff: none (local Docker with local-k-a, local-k-b; `golden_sessions_match_expectations`,
`the_pack_of_every_golden_session_is_unchanged`).

Round 2 (review 0412 r1): f1 the pack layer counts and ask times read `pack_rules::counted_episodes`
(no episode of a polluted point with 2+ sessions; closes the base leak "only B fails"); f2 only the
part of a polluted cluster inside a clean cluster is dropped, the rest stays `not_confirmed`.

