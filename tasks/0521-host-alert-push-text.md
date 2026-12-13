---
id: 0521
title: "Host alert push: words instead of the code, the alert language, no repeat at each restart"
status: blocked
priority: p2
size: s
depends:
branch: t3/task-0521
---

## Why

Journey audit J1 (task 0517, gap G4). Run of the 1.0.0 .deb on 2026-12-13 with a local ntfy
receiver: the push title was `linkwatch: clock_unsynced`, the code of the host alert. The body
was English with `lang` not set; the code ignores `[alerts] lang` for host alerts
(`crates/lw-run/src/observer.rs`, `advisor_alert`: `format!("linkwatch: {}", alert.as_str())`
and `format!("linkwatch: {code} cleared")`). The same push came again after each service
restart (3 times in 3 minutes), because the cooldown lives in memory. An upgrade restarts the
service, so each upgrade can push again. Kind: behaviour (alert text). Model: Sonnet.

## Done when

- [ ] The title and body of a host alert push and of its "cleared" push are words in the
      alert language (`[alerts] lang`, EN and natural UK), from message codes, not from
      `as_str()`. The code can follow in brackets.
- [ ] A host alert that was active before a restart of the same session does not push again
      after the restart (state from the session events or a small state file; the worker
      decides and says why). A new condition still pushes.
- [ ] Tests: a title test fails when the title contains the bare code without words; a
      restart test (two runs of one session with `ClockUnsynced` active) fails on a second push.
- [ ] CHANGELOG `Unreleased`.

## How to check

`cargo test -p lw-run` on the CI host. Put `alert.as_str()` back into the title: the title test
fails. Remove the restart rule: the restart test fails.
