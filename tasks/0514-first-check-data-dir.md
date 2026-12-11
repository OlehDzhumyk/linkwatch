---
id: 0514
title: On a clean install, the documented first check fails on data_dir before the first start
status: todo
priority: p2
size: xs
depends:
branch: t3/task-0514-first-check
---

## Why

Clean install of 1.0.0 from the GitHub .deb on the lab host (2026-12-11). postinst prints:
run `sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check`, then start the
service. The check says `FAIL data dir /var/lib/linkwatch: Permission denied (os error 13)` and
`readiness: NO-GO`. The directory does not exist yet: the unit makes it (`StateDirectory=linkwatch`)
only at the first start. The user `linkwatch` cannot make a directory in `/var/lib`. After
`systemctl start linkwatch` the service runs and the dir is there. A first-time user sees NO-GO
for a step that is not wrong. Target: 1.0.1.

## Done when

- [ ] On a clean install, the check that postinst prints gives no FAIL for data_dir (for example postinst makes `/var/lib/linkwatch` owned by linkwatch with mode 0750, or the check says the service makes it at the first start).
- [ ] packaging/deb/maintainer.test.sh has a row for a clean install with no data dir.

## How to check

The maintainer test row fails on the code of 1.0.0 and passes with the fix.
