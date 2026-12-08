---
id: 0412
title: A polluted point that failed neither confirms nor denies (compare and pack)
status: todo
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

## Done when

- [ ] State table (clean or polluted, failed or up, per point) before code; rows f2 and f3 red on base.
- [ ] A failed polluted point is left out of `affected` for kind and pack, in one lw-core function.
- [ ] Golden diff explained per entry, or none.
- [ ] Owned files: 
- [ ] Arch 15 f3: compare `Trust::of` and the pack call one function for "polluted" (no second call shape). f4: kind.rs:57 and :78 test the polluted-wire condition once.

## How to check

Full CI; local golden check (verify-changed.sh).

