---
id: 0676
title: "Audit: each value that the network and the hardware can give, on each platform"
status: done
priority: p1
size: m
depends: 
branch: t3/task-0676
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". The two earlier specifications answer "which fault does this prove". Nobody made a full list and proved that it has no hole. Not in any document today: interrupts, Bluetooth during the session, PCIe errors, disk health, states of the neighbour table.

Scope (owner 2026-12-22): the network, and the hardware as far as it touches the connection. Other host values (for example disk health) only when they can disturb a measurement.

## Done when

- [x] `docs/design/collection-inventory.md`: one table for each group (link, address, neighbours and ARP, route, DNS, transport, Wi-Fi, cable, router, internet, CPU, memory, disk, power, heat, USB and PCIe, clock, system log), one column for each of Linux, macOS and Windows.
- [x] Each cell: collected (file and line), planned (task), missing, impossible (source), or refused (reason).
- [x] Each missing value has: source, right that it needs, load, bytes per day, private data, size, proposal. "It answers no question today" is not a reason to refuse: the owner wants the data first. Private data, a new permission and load are reasons.
- [x] Linux: the sources in `/proc` and `/sys` are read once on the lab host. macOS: the sources that section 6.2 names ran on the development Mac. Both without a change of the system. The text shows no raw value. The other reads are not proved here: 0682, 0683, 0685, 0686 (Linux) and 0678, 0689 (macOS) prove them.
- [x] New task files for the missing values, and a list of the decisions that only the owner can take.

## How to check

A sample of 15 rows, checked by the reviewer in the code.

Files you own: `docs/design/collection-inventory.md`, `tasks/**`
