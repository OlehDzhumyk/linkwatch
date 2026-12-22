---
id: 0573
title: At home a new measurement starts after 5 s, with Cancel
status: done
priority: p1
size: m
depends: 0572
branch: t3/task-0573
---

## Why

The dialog before each measurement is the question that the owner sees most. Spec: §8 item 7.

## Done when

- [x] A state table is in this file before the code: start, cancel, second request, revoked key, end of "everyone", restart, failed start, closed tab.
- [x] With `"undo": true` at home the service starts the measurement after 5 s, also when the tab is closed. Each owner browser sees it and can cancel it. `Anonymous` and guests do not learn from `GET /api/control` if the network is home.
- [x] Not at home the answer is 409 and the page shows the dialog as today. A request without `undo` works as before.
- [x] A key that is revoked in the 5 s starts nothing. The same holds for a request without a key when "everyone" or the home path ends. The 10 s limit between switches holds.
- [x] Texts in EN and UK. `dist` and the ts-rs types are committed.

## How to check

Rejects: a cancel at 4 s still ends the running session, a closed tab loses the switch, or a switch without a key starts after "everyone" is off.

Tests with a paused clock and the test control channel. UI rows for home and not home.

Model: Opus (it stops a running session; state logic).

## State table (written before the code)

The service keeps one slot in memory. Its states: **empty**, **waits** (5 s run), **starts** (the run loop has
the switch), and an end: **started**, **cancelled**, **no_access**, **not_home**, **failed**, **unknown**. An end stays for 1 h
or until the next accepted switch, so that a page that was closed can show it. "POST" is
`POST /api/control/session` with `"undo": true`; "plain" is the same without it. "Bar" is the line of an owner page
with the countdown. "The rule" is one function for the new request and for the end of the 5 s: control is on, the way
in still counts, and the state of the request is `home`.

| # | Before | Event | After | HTTP answer | Each owner browser |
|---|---|---|---|---|---|
| 1 | empty or an end | POST at home, right body, limit free | waits | 202 with id, point, `left_ms` | bar: "{point}: the new measurement starts in {n} s." and "Cancel" |
| 2 | empty or an end | POST, the state is `off`, `away`, `router_changed` or `unknown` | the same | 409 | the browser that asked: the question of today; others: nothing |
| 3 | any | POST with a wrong point, text or field, from any network | the same | 400 at once | the dialog of the browser that asked shows the error |
| 4 | waits | cancel with its id, from any owner | cancelled; the task ends | 200 | "cancelled, the running measurement goes on" |
| 5 | cancelled | the same cancel again (double press, second browser) | cancelled | 200 | as 4 |
| 6 | starts or started | cancel with its id | the same; the new session goes on | 409 "has already started" | "too late to cancel", then the point that is measured |
| 7 | waits (or empty) | cancel with another id (an old page, before a restart) | the same | 409 "does not wait" | the state of now |
| 8 | waits | a second POST or plain, from any owner | waits, the first one | 409 "another switch is in progress" | the bar of the first one; the dialog of the second says that one waits |
| 9 | waits | 5 s end, the rule holds | starts, then started | – (the POST has its answer) | "switching", then "measuring at {point}" |
| 10 | waits | the key of the browser that asked is revoked, or ends by its date | at 5 s: no_access; nothing starts | – | "did not start: the device that asked has no access now" |
| 11 | waits | the owner token changes (asked by a key, an old cookie or Bearer) | at 5 s: no_access | – | the pages need a new sign-in; then as 10 |
| 12 | waits, asked without a key | "everyone" ends, home mode ends, or one of E1-E5 fails | at 5 s: no_access | – | as 10, for browsers with a key |
| 13 | waits, asked with a key | the network is not home any more, the router changed, facts older than 15 s, home mode is off | at 5 s: not_home | – | "did not start: that device is not on the home network now" |
| 14 | waits | the service stops or restarts | empty; the task ends | – | "did not start: the service restarted", when the last answer is younger than 10 s; else the bar closes |
| 15 | starts | the run loop answers with an error, or is busy | failed, with the error | – | "did not start. {error}" until a person closes it, 1 h at most. Also in the journal |
| 16 | waits | the tab closes, or the phone sleeps | waits, then as 9 | – | the others: as 9. This one, when it is back: the state of now |
| 17 | waits | cancel and the end of the 5 s at the same moment | one lock, one winner: 4 or 6 | 200 or 409 | as 4 or 6 |
| 18 | empty or an end | plain, any network | the end is cleared; no wait | as before: 200, 429, 500, 503, 504 | as before |
| 19 | any | POST or cancel by a `view` key; without access | the same | 403; 401 | – |
| 20 | starts | no answer of the run loop in 60 s. It has the switch and can still start it | unknown | – | "no answer yet, look at the point that is measured now" until a person closes it, 1 h at most. Also in the journal |

The 10 s limit counts from the **start** of a switch:

| Sequence | Answer |
|---|---|
| plain at 0 s, POST or plain at 3 s | 429, as before |
| POST at 0 s, start at 5 s, POST or plain at 14 s | 429; free at 15 s |
| POST at 0 s, cancel at 4 s, POST at 4 s | 202: a cancelled switch made no session, so it does not use the limit |
| the same with no_access or not_home | 202 or 409 by the rule: no limit used |

Who learns what: only an owner answer of `GET /api/control` has the field `undo` (home or not, the switch). The field
is absent for a guest and for `Anonymous` in each state, so its absence says nothing. The live stream tells only
owners to read it again.
