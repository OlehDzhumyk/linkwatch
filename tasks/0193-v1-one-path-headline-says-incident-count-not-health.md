---
id: 0193
title: V1: the headline of a one-path session counts incidents and says nothing about health
status: blocked
priority: p2
size: s
depends: 
branch:
---

## Why

Live-data test of master (cd54699), web report headline (`verdict::headline`, code
`single_incidents`). One Wi-Fi path (the cable path never had link) with 99.98 % availability
over 5 days gives: "Single monitored path had 73 incident(s); add a second path to separate
Wi-Fi from the line." One day with 7 one-second drops (99.992 %) gives "had 7 incident(s)".

Problems for the reader:

1. It reads as a warning. 67 of the 73 are 1 s micro-drops; availability and longest outage
   are not in the sentence.
2. "Add a second path" is wrong when a second path is configured and had no link (the finding
   `f_never_link` knows it). The advice should say: connect the cable.
3. The count includes incidents that task 0191 shows are scan tails.

Failing input (synthetic): Wi-Fi path with 86 400 `Ok` ticks and 7 isolated 1 s drops, plus a
cable path with `no_link` in every tick. Expected headline: health first (availability, longest
outage), then the cable-has-no-link advice. Today: the sentence above.

Model: Sonnet. Kind: behaviour change; new message codes need EN and UK text in
`locale_en.ts` and `locale_uk.ts` (natural Ukrainian) and in the support pack i18n.

## Done when

- [ ] The headline for the failing input names the availability and the longest outage, and tells the user to connect the cable (code with EN and UK text).
- [ ] A one-path session with no second interface keeps the "add a second path" advice.
- [ ] Table row in the `verdict` tests; fails on the old code. Golden diff explained per entry.
- [ ] Web, support pack and (after task 0194) CLI show the same sentence.

## How to check

`TARGET_VOLUME=lw-target-0193 scripts/ci.sh --docker` passes.

## Blocked

`support_report::tests::every_headline_code_has_a_ukrainian_pack_text` needs Ukrainian pack
texts for `single_health` and `single_health_no_link` in `src/support_report/i18n/headline.rs`
(owned by another worker). The texts to use are `vc.single_health*` in `locale_uk.ts`.
