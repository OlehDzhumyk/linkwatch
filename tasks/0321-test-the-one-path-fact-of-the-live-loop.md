---
id: 0321
title: "1.0: test the one-path fact of the live loop (architecture review 2, must)"
status: done
priority: p1
size: xs
depends: 0317
branch: t3/task-0321
---

## Why

Architecture review 2 (`.git/handover/1-0-arch-review-2.md`, must, CONFIRMED): `classify::one_path`
is the one source of `LiveSnapshot::one_path` (ADR 0010 rule 3), and no test called it; the
mutants `== 1` to `<= 1` and "always false" passed every test.

## Done when

- [x] The `verdict_input_tests` table checks `verdict_of_tick` (verdict and one-path fact): case A
      (Ethernet only, Wi-Fi never had carrier), case B (Wi-Fi alone, cable unplugged 5 s and 30 s
      ago), two paths, no path.
- [x] tick.rs stays under 500 lines: the table moved to `tick/verdict_input_tests.rs`.
- [x] Both mutants fail the test.

## How to check

`sh scripts/verify-changed.sh` in Docker; the two mutants by hand.
