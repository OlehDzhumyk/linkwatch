---
id: 0573
title: At home a new measurement starts after 5 s, with Cancel
status: todo
priority: p1
size: m
depends: 0572
branch:
---

## Why

The dialog before each measurement is the question that the owner sees most. Spec: §8 item 7.

## Done when

- [ ] A state table is in this file before the code: start, cancel, second request, revoked key, end of "everyone", restart, failed start, closed tab.
- [ ] With `"undo": true` at home the service starts the measurement after 5 s, also when the tab is closed. Each owner browser sees it and can cancel it. `Anonymous` and guests do not learn from `GET /api/control` if the network is home.
- [ ] Not at home the answer is 409 and the page shows the dialog as today. A request without `undo` works as before.
- [ ] A key that is revoked in the 5 s starts nothing. The same holds for a request without a key when "everyone" or the home path ends. The 10 s limit between switches holds.
- [ ] Texts in EN and UK. `dist` and the ts-rs types are committed.

## How to check

Rejects: a cancel at 4 s still ends the running session, a closed tab loses the switch, or a switch without a key starts after "everyone" is off.

Tests with a paused clock and the test control channel. UI rows for home and not home.

Model: Opus (it stops a running session; state logic).
