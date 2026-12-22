---
id: 0712
title: "Load test 5: compare the home result with the internet speed test"
status: blocked
priority: p3
size: s
depends: 0711
branch:
---

## Why

"Is it my Wi-Fi?" has an answer when the same Wi-Fi carried two times more inside the home than from the internet.
Blocked: owner decisions and the pause (owner 2026-12-22). It waits for D1 and D2 of [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) and for the word that work can start.
Specification: section 5.2, rule "The comparison with the internet test" of that document.

## Done when

- [ ] The sentence appears only when each condition of the rule is true. One test row for each condition that is false.
- [ ] Test: the speed test ran over the cable of the same device, and the home test over its Wi-Fi: no sentence.
- [ ] Test: the home result is 1.5 times the internet result: no sentence, and no opposite sentence ("the Wi-Fi is the limit").
- [ ] A row "At least N" is enough for the sentence. The word "probably" is in both languages.
- [ ] The support pack has the home result only together with this sentence. It creates no ask to the provider.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host.

Files you own: `crates/lw-core/src/analyze/load_place.rs`, `src/cli/load_test.rs`, `crates/lw-support-report/src/**`, `CHANGELOG.md`, `tasks/0712-*.md`
