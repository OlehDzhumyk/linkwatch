---
id: 0534
title: Manager events (0426) follow-ups: bundle codes, real bus check, gap meaning, netdev group
status: done
priority: p3
size: s
depends: 0426
branch: t3/task-0534
---

## Why

Reviews 0426 r1 and r2 (reviews/2026-12-13-0426-claude-opus-5-5-r1.md, -r2.md) left these open.

## Done when

- Moved to 0598: f4: the evidence bundle keeps the codes of a `manager` event (a manager arm in `crates/lw-store/src/evidence/redact.rs`); still no name, path or address. A test fails on master.
- Moved to 0601: f2: one short manual run with NetworkManager on a real system bus. No real host is reachable now (2026-12-22).
- Moved to 0600: f7: the analyzer task that first reads `manager` gaps states that a gap means "maybe lost" and can count a device outside the run.
- [x] f6: wpa_supplicant and iwd are readable for a user who wants it. Owner decision 2026-12-22: option a.
  - The package, `deploy/install.sh` and the service do not add the user `linkwatch` to the group `netdev`. The unit does not change.
  - The guide has a manual opt-in with the risk: a member can make a vulnerable wpa_supplicant write files as root (Debian bug 1148985).
  - Without the group the log of the service gives the reason and names the part of the guide. It does not tell the user to add the group.

## Result f6 (2026-12-22)

- Guide: `docs/INSTALL.md`, "The group `netdev`": what the group gives, the risk, how to check a system, the commands to add and to remove, Fedora.
- Log: `refused_text` in `crates/lw-run/src/managers_task.rs`, one line for each streak of `permission`. The line for NetworkManager and systemd-networkd has no pointer, because the group does not help there.
- Design: `docs/design/EVIDENCE-AND-CANARY.md`, row N15 and answer 10 (with the rejected options).
- Kept from the first version of this branch, because it is useful without the group:
  - A new install enables the service also when systemd does not run (an image build). An update still changes nothing.
  - A failed `daemon-reload` gives one line, and the install goes on.
  - `preinst` does not write its note through a link. The `.rpm` deletes an old note, so an update does not enable a disabled service.
  - `deploy/install.sh --uninstall` says that the user stays. The script has a table test now: `packaging/install-script.test.sh`.
- Guard: the three table tests of the scripts fail when a script changes a group or starts the service.
- Debian 12 container with systemd and a real wpa_supplicant (aarch64, no Wi-Fi interface), from the published 1.1.1 to a package of this branch:

| Step | Result |
|---|---|
| Update, first install; the group `netdev` exists | not a member |
| Service without the group | `not_seen` `permission`, and the log line with the pointer |
| The check of the guide | no line for the bug: Debian 12 (2:2.10-12+deb12u3) has no correction |
| The command to add | the process has the group; no `not_seen` for wpa_supplicant |
| Update; removal and a new install | still a member |
| The command to remove, then an update | not a member; the log line is back |

- NOT checked: a Wi-Fi interface and its reason codes, iwd (it does not start in the container), NetworkManager (task 0601), Ubuntu, Raspberry Pi OS, x86_64, SELinux in enforcing mode. No test reads the log line from the running service; the container run did.

## How to check

Full CI on the CI host.
