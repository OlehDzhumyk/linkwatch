---
id: 0412
title: A polluted point that failed neither confirms nor denies (compare and pack)
status: in_progress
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

A polluted episode does not join clean episodes into one incident: clean and polluted episodes
are clustered apart; a polluted cluster that overlaps a clean cluster is dropped (it is not
`not_confirmed`: a clean point failed then).

## Done when

- [ ] State table (clean or polluted, failed or up, per point) before code; rows f2 and f3 red on base.
- [ ] A failed polluted point is left out of `affected` for kind and pack, in one lw-core function.
- [ ] Golden diff explained per entry, or none.
- [ ] Owned files: 
- [ ] Arch 15 f3: compare `Trust::of` and the pack call one function for "polluted" (no second call shape). f4: kind.rs:57 and :78 test the polluted-wire condition once.

## How to check

Full CI; local golden check (verify-changed.sh).

