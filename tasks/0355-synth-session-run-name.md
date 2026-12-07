---
id: 0355
title: "SynthSession takes a run name; the restart_gap test uses it instead of hand-written day files"
status: todo
priority: p3
size: s
depends: 0341
branch:
---

## Why

Architecture review 6 f12 (routed to 0341; 0341 NOT DONE: it needs `lw-store`). The restart_gap
test writes day files by hand, so a change of the file format does not reach it. `SynthSession`
(`crates/lw-store/src/synth.rs`) always writes the run `"synth"`, so a test cannot make two runs
with a restart gap through it.

## Done when

- [ ] `SynthSession` can start a second run with its own name and boot id (an option or a method);
      the default stays `"synth"`.
- [ ] The restart_gap test(s) build the session through `SynthSession`; no hand-written day lines
      stay in them.
- [ ] Each changed test still fails when the gap is not reported (break the rule once and say so).
- [ ] No golden change.

## How to check

`TARGET_VOLUME=lw-target-0355 sh scripts/verify-changed.sh`.

## Follow-ups

