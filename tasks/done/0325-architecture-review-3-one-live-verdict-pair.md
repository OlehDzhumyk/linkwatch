---
id: 0325
title: "Architecture review 3: keep the LiveVerdict pair whole, test the overlapping restart, fix stale names"
status: done
priority: p2
size: s
depends:
branch: t3/task-0325
---

## Why

Architecture review 3 (`.git/handover/1-0-arch-review-3.md`, 8/10, no must) after 0321, 0324,
0322, 0323. Should 1: the live verdict and its one-path fact were split again into a bool
(`Caveat.one_path` in the alert, `OnePath.live: Option<bool>` in the headline), two more places
where the pair can drift. Should 2: the branch of `record_no_link` for a new run inside the time
of the last span (clock step back) had no test. Should 3: ADR 0010 and the CHANGELOG named the
removed `LiveSnapshot::one_path`.

## Done when

- [x] The alert (`OutageAlert::on_verdict`, `decide`, `outage_msg`) takes a `LiveVerdict`;
      `Caveat` is gone. `OnePath.live` is `Option<LiveVerdict>`.
- [x] A test row for a restart inside the span after a step back; it fails when the branch is
      deleted (mutant checked).
- [x] ADR 0010 and the CHANGELOG name `LiveSnapshot::verdict` (`LiveVerdict`).
- [x] No golden change; every assert of the changed tests kept.

## Not done

- Should 5 (delete the mirror test in `live_verdict.rs`): the owner rule forbids deleting a test.
- Should 4, the nits and the other subtraction items: in `.git/handover/1-0-arch-review-3.md`
  for a later task.

## How to check

`sh scripts/verify-changed.sh`.

## Review (second family, gemini-4-neon, 2026-12-06)

Round 1: safe, confidence high. Nits applied: a row where `r2` comes before the span of `r1`
and `r1` has an outage at 200..205 (`RouterProblem` stays; it fails when the inner guard
`ts + tick > iv.0` is removed, mutant checked); `unwrap_or_else` in `OnePath::says`. Nit 3
(spans keep no run id) is a known limit, written in `record_no_link`.
