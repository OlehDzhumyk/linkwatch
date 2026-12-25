---
id: 0830
title: "A web command says the true cause when the service runs but its web server does not answer"
status: done
priority: p2
size: s
depends: 0828
branch: t3/task-0830
---

## Why

Task 0828 forced two cases in which the service runs and `web open`, `web approve`, `web devices`, `web revoke` and `web home` say "The linkwatch service does not answer on ...: sudo systemctl start linkwatch". The advice is wrong: the service is started already.

1. The command comes before the web server listens. `run` starts the web server in a task of its own, and the service sends READY to systemd without a wait for it. So `systemctl start` can return first. The window was not measured; it is normally short.
2. The port was busy when the service started. The service logs "web UI not available" one time, measures on and does not try the port again. When the other program is gone, nothing listens. `web token` names this case; the other commands do not.

Lower: on a very slow disk (over 1 s for two `fsync`) `web revoke` says "no full answer from the service in 1 s" although the key ends. The text says that already ("A change can be done already").

## Done when

- [x] Case 2: the text of the commands names both causes (the service is stopped, or its port was busy at the start) and the step for each. One text for all commands, with a test.
- [x] Case 1: READY goes out after the web server listens or gave up, or the text says to try again after some seconds. A web server that cannot start never stops the monitor (`fs_e03`).
- [x] Decide if the service tries a busy port again. If yes: its own task. Decided: not in this task; task 0846.

## How to check

A test for each case that is red before the change. The checks of AGENTS.md "Verifying".
