---
id: 0740
title: "Fault lab 1: the truth file and the scorer"
status: blocked
priority: p2
size: m
depends:
branch:
---

## Why

Nobody knows how often linkwatch names the correct cause. The golden files show only that an answer did not change.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 2 to 4 and 5. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] `tools/fault-lab/scenarios.json` holds each row of section 5: id, source, faults, `accept`, `limit`. A row without a source is an error.
- [ ] `tools/fault-lab/score.py` reads `truth.jsonl`, the output of `linkwatch analyze --json` and the samples. It writes one TSV line per fault and the table of section 2. Python standard library only.
- [ ] Test with the artificial answers of three false programs. Always "network": wrong in each host row. Always `inconclusive`: 0 right, and not counted as wrong. Always silent: each fault is missed. A scorer that counts `inconclusive` or silence as "not wrong, so right" is red here.
- [ ] Test: a correct answer for the wrong path is not "right". A scorer that compares only the time is red.
- [ ] Test: the wall clock steps by 1 h during the fault. The match stays correct. A scorer that compares wall times directly is red.
- [ ] Test: `host_and_network` for a pure host fault is a wrong blame of the network, not "half right".
- [ ] Test: an unknown word in `cause` or `attribution` stops the scorer with an error. A missing report is an error, not "missed".
- [ ] An invalid fault is not scored, and the table shows its count.
- [ ] The table shows the 95 % range (Wilson) and `3 / n` for zero errors. Test values: 18 of 20 gives 70 % to 97 %.
- [ ] The naive rule of section 2 has its own column.
- [ ] The scorer reads no file under `crates/` and no `expect.json`. Its window and quiet times are its own constants with a reason.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No product file changes.

## How to check

`python3 -I tools/fault-lab/test_score.py`, without root and without a network. The line in `scripts/ci.sh` comes with task 0744, because that file is protected.

Files you own: `tools/fault-lab/score.py`, `tools/fault-lab/test_score.py`, `tools/fault-lab/scenarios.json`, `tasks/0740-*.md`
