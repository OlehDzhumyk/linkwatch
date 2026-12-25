---
id: 0747
title: "Fault lab 8: trial of simulated Wi-Fi"
status: blocked
priority: p3
size: s
depends: 0745
branch:
---

## Why

Blocked, 2026-12-25: it waits for a host that can load the simulated Wi-Fi driver.

The namespaces have no Wi-Fi events. `mac80211_hwsim` can give a roam and a deauth, but it needs a kernel module.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), section 6, level (c). Accepted by the owner, 2026-12-23.

## Done when

- [ ] The trial answers one question: does linkwatch record a real `roam` event and a `wifi_disconnect` with `by_ap` from a simulated radio?
- [ ] One roam between two access points and one deauth, each with a witness that is not linkwatch (`iw event` or the log of `hostapd`).
- [ ] The result is yes or no with the evidence. If the kernel of the disposable machine has no module, the result is "not possible there", with the command and its answer.
- [ ] The text says what it does not prove: no busy channel (the simulation always gives 12.5 %), no loss, no real driver.
- [ ] No module is loaded on a computer of the owner. The script refuses to run without the variable of the disposable job.
- [ ] A recommendation: more rows, or stop.
- [ ] The access point has another MAC than `02:00:00:00:00:00`: linkwatch reads that one as hidden (review 0700 r1, f4).

## How to check

The artifact of one run by hand has the two events with their times.

Files you own: `tools/fault-lab/hwsim/**` (new), section 6 of `docs/design/fault-lab.md`, `tasks/0747-*.md`
