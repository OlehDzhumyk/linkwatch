---
id: 0639
title: "Spec: how good are the data of this device, a calibration that is used, and which low-level sources to add"
status: done
priority: p1
size: m
depends:
branch:
---

## Why

Owner 2026-12-22: "It is important that we surely have the data about everything that concerns the measurements. The
calibration mode must be better. Which low-level network data could we collect?"
Now a person cannot see which signals the adapter and the driver give, which are absent and which contradict each other.
`calibrate` pings the router for 60 s; `analyze` and `compare` do not read its result, and it does not look at the radio.
It also counts an unreadable error counter as 0 (`nic_error_sum`, `crates/lw-check/src/calibrate.rs`).

Owner 2026-12-22, answer to the table of low-level sources: "I agree to the low-level changes." Accepted: kernel packet
time stamps, `TCP_INFO` of our own probes, path MTU. Monitor mode: a trial first (task 0559). Refused: a capture of all
packets. The checks of the data quality and the new `calibrate` still need the owner's yes on the spec.

## Done when

- [x] `docs/design/measurer-quality.md` has one table of all signals that a conclusion uses: source, how we know that it is present, how we know that it is plausible, what we cannot know, and what the conclusion does without it.
- [x] It defines the checks (for example: two antennas far apart, a counter that never moves, a busy share below the receive share, a constant signal, a clock step, late ticks) with limits, reasons and false alarms.
- [x] It defines the new `calibrate`: alone, and with a second device side by side; how long it stays valid; and where `analyze`, `compare` and the trust of the observer read it.
- [x] It ranks the low-level sources that we do not collect, with value, load, needed permission and privacy: kernel time stamps, `TCP_INFO` of our own probes, retransmissions, path MTU, monitor mode (with task 0559), packet capture. It says which ones we refuse and why.
- [x] It lists the implementation steps as small tasks and at most 5 decisions for the owner, each with a recommended option.
- [x] The owner accepts the spec before code. The three accepted sources need no second yes: their steps come first. (Owner 2026-12-22: option a for each decision; the analysis part waits until the collection ends.)

## How to check

Review of the document against the code. No code in this task.
