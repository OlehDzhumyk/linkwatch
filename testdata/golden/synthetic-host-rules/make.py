#!/usr/bin/env python3
"""Write the synthetic golden fixture `synthetic-host-rules` (no real data) next to this file.

Usage:
    python3 -I testdata/golden/synthetic-host-rules/make.py

Tasks 0496 and 0502 (review 0496 r1 f3): one Wi-Fi adapter and one cable, 1 s ticks, three parts.
Each part fails the golden test when its rule goes back:

- A, partial cross-path overlap: `wlo1` loses the router for 100 s; the cable loses it for the first
  40 s only (40 < half of 100). The Wi-Fi episode is `wifi_problem`, the cable episode
  `router_problem`, and the incident is named by the Wi-Fi episode.
- B, power save on, then off: two 2 s Wi-Fi drops. Power save is on from 250 s to 400 s (a reading
  every 10 s). The drop at 300 s is the observer's (`observer_likely`); the drop at 500 s, with power
  save off, is a Wi-Fi drop.
- C, resume, driver reset, long outage: the host sleeps from 600 s to 900 s (`suspend_gap` at
  900 s), the driver of `wlo1` resets at 900 s, and `wlo1` does not reach the router for 900 s; the
  cable stays fine. The suspend explains at most 30 s and the reset at most 60 s: a network incident.

The output is deterministic. After a change, run `LINKWATCH_UPDATE_GOLDEN=1 cargo test golden` and
review the diff of the expect files.
"""

import json
import os
from datetime import datetime, timedelta, timezone

NAME = "synthetic-host-rules"
START = datetime(2026, 1, 16, 10, 0, 0, tzinfo=timezone.utc)
RUN = "synthetic-run"
TICKS = 1860
GATEWAY = "192.0.2.1"
ADDRS = {"wlo1": "192.0.2.10", "eth0": "192.0.2.11"}
ROLES = {"wlo1": "wifi", "eth0": "ethernet"}
GW_RTT = {"wifi": 3.0, "ethernet": 1.0}
WIFI_EVERY = 10  # seconds between Wi-Fi station records
SLEEP = (600, 900)  # the host sleeps: no samples, no records


def stamp(i):
    return (START + timedelta(seconds=i)).strftime("%Y-%m-%dT%H:%M:%S.000Z")


def state(i, iface):
    if iface == "wlo1":
        if 100 <= i < 200 or 300 <= i < 302 or 500 <= i < 502 or 900 <= i < 1800:
            return "lan_down"
    elif 100 <= i < 140:
        return "lan_down"
    return "ok"


def power_save(i):
    return 250 <= i < 400


def sample(iface, st):
    """One sample. The probe results follow the state, so `--reclassify` agrees with it."""
    role = ROLES[iface]
    ok = st == "ok"
    return {
        "iface": iface,
        "role": role,
        "link": {"present": True, "up": True, "carrier": True, "ipv4": ADDRS[iface], "prefix_len": 24,
                 "gateway": GATEWAY, "rx_bytes": 0, "tx_bytes": 0},
        "gw": {"ok": True, "rtt_ms": GW_RTT[role]} if ok else {"ok": False, "err": "timeout"},
        "isp": {"ok": True, "rtt_ms": 9.0} if ok else {"ok": False, "err": "timeout"},
        "net": {"ok": 3, "of": 3, "rtt_ms": 15.0} if ok else {"ok": 0, "of": 3, "rtt_ms": None},
        "rx_delta": 1000 if ok else 0,
        "tx_delta": 500 if ok else 0,
        "state": st,
        "speedtest_active": False,
    }


def station(i):
    return {"iface": "wlo1", "connected": True, "freq_mhz": 5180, "channel": 36, "signal_dbm": -55,
            "power_save": power_save(i)}


def main():
    d = os.path.dirname(os.path.abspath(__file__))
    day = START.strftime("%Y%m%d")
    meta = {"v": 1, "session": NAME, "started": stamp(0), "host": "host-synthetic",
            "version": "0.0.0-synthetic", "config": {"intervals": {"probe_ms": 1000}}}
    with open(os.path.join(d, "meta.json"), "w") as f:
        json.dump(meta, f, indent=2)
        f.write("\n")
    seq = 0

    def env(i, rec):
        nonlocal seq
        seq += 1
        return json.dumps({"v": 1, "run": RUN, "seq": seq, "ts": stamp(i), "mono_ns": i * 1_000_000_000, **rec},
                          separators=(",", ":")) + "\n"

    events, samples, wifi = [], [], []
    events.append(env(0, {"type": "event", "kind": "start", "version": "0.0.0-synthetic", "boot_id": "boot-synthetic"}))
    for i in range(TICKS):
        if SLEEP[0] <= i < SLEEP[1]:
            continue
        if i == SLEEP[1]:
            events.append(env(i, {"type": "event", "kind": "suspend_gap", "secs": float(SLEEP[1] - SLEEP[0])}))
            events.append(env(i, {"type": "event", "kind": "host_alert", "alert": "driver_reset",
                                  "detail": "wlo1: kernel ifindex changed 3 -> 7", "iface": "wlo1",
                                  "cause": "index_change"}))
        for iface in ROLES:
            samples.append(env(i, {"type": "sample", **sample(iface, state(i, iface))}))
        if i % WIFI_EVERY == 0:
            wifi.append(env(i, {"type": "wifi", **station(i)}))
    events.append(env(TICKS - 1, {"type": "event", "kind": "stop", "reason": "synthetic"}))
    for stream, lines in (("events", events), ("samples", samples), ("wifi", wifi)):
        with open(os.path.join(d, f"{stream}-{day}.jsonl"), "w") as f:
            f.writelines(lines)


if __name__ == "__main__":
    main()
