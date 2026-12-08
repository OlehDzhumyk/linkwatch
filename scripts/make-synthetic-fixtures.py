#!/usr/bin/env python3
"""Write the synthetic golden fixtures (no real data) into testdata/golden/.

Usage:
    python3 -I scripts/make-synthetic-fixtures.py [out_root]      # default: testdata/golden

Each fixture is a short session built from a table of per-tick path states. The output is
deterministic: the same script gives the same files. After a change, run
`LINKWATCH_UPDATE_GOLDEN=1 cargo test golden` and review the diff of the expect files.

Fixtures:
- synthetic-three-paths: two Wi-Fi adapters and one cable. Three outages:
  both Wi-Fi adapters lose the router (cable fine), one Wi-Fi adapter loses the router while
  the cable loses the ISP hop (the second adapter fine), and all three lose the ISP hop.
- synthetic-router-reboot: one Wi-Fi adapter and one cable. A router reboot drops both links
  (the cable loses carrier at the same second as the Wi-Fi). Later the cable is unplugged for a
  long time, and a Wi-Fi drop in that time is a single-path case, not a router problem.
- one-path-wifi: one Wi-Fi adapter only (task 0310, ADR 0010), with Wi-Fi station records for the
  signal. Three outages: a clean `wan_down` one (the router answers in every tick, so one path
  names the layer), a mixed one (one fifth of its ticks do not reach the router: `single_path`),
  and a clean `isp_down` one at -78 dBm (weak signal, but the router answered: not blinded).
"""

import json
import os
import sys
from datetime import datetime, timedelta, timezone

START = datetime(2026, 1, 16, 10, 0, 0, tzinfo=timezone.utc)
RUN = "synthetic-run"

GATEWAY = "192.0.2.1"
ADDRS = {"wlo1": "192.0.2.10", "wlo2": "192.0.2.12", "eth0": "192.0.2.11"}
ROLES = {"wlo1": "wifi", "wlo2": "wifi", "eth0": "ethernet"}
GW_RTT = {"wifi": 3.0, "ethernet": 1.0}
WIFI_EVERY = 5  # seconds between Wi-Fi station records


def stamp(i):
    return (START + timedelta(seconds=i)).strftime("%Y-%m-%dT%H:%M:%S.000Z")


def link(iface, state):
    if state == "link_down":
        return {"present": True, "up": False, "carrier": False, "ipv4": None, "prefix_len": None,
                "gateway": None, "rx_bytes": 0, "tx_bytes": 0}
    return {"present": True, "up": True, "carrier": True, "ipv4": ADDRS[iface], "prefix_len": 24,
            "gateway": GATEWAY, "rx_bytes": 0, "tx_bytes": 0}


def sample(i, iface, state):
    """One sample. The probe results follow the state, so `--reclassify` agrees with it."""
    role = ROLES[iface]
    s = {"iface": iface, "role": role, "link": link(iface, state)}
    if state == "link_down":
        s.update(net={"ok": 0, "of": 3, "rtt_ms": None}, rx_delta=0, tx_delta=0)
    else:
        gw_ok = state in ("ok", "isp_down", "wan_down")
        isp_ok = state in ("ok", "wan_down")  # wan_down: the provider answers, no target does
        s["gw"] = {"ok": True, "rtt_ms": GW_RTT[role]} if gw_ok else {"ok": False, "err": "timeout"}
        s["isp"] = {"ok": True, "rtt_ms": 9.0} if isp_ok or i < 5 else {"ok": False, "err": "timeout"}
        s["net"] = {"ok": 3, "of": 3, "rtt_ms": 15.0} if state == "ok" else {"ok": 0, "of": 3, "rtt_ms": None}
        s.update(rx_delta=1000 if state == "ok" else 0, tx_delta=500 if state == "ok" else 0)
    s.update(state=state, speedtest_active=False)
    return s


def station(iface, signal_dbm):
    return {"iface": iface, "connected": True, "freq_mhz": 5180, "channel": 36, "signal_dbm": signal_dbm}


def write_session(out_root, name, ticks, states_at, signal_at=None):
    """`states_at(i, iface)` gives the state of an interface at tick `i`.

    `signal_at(i)` gives the Wi-Fi signal of `wlo1`; with it, the session gets a `wifi` stream with
    one station record every `WIFI_EVERY` ticks."""
    d = os.path.join(out_root, name)
    os.makedirs(d, exist_ok=True)
    seq = 1
    day = START.strftime("%Y%m%d")
    meta = {"v": 1, "session": name, "started": stamp(0), "host": "host-synthetic",
            "version": "0.0.0-synthetic", "config": {"intervals": {"probe_ms": 1000}}}
    with open(os.path.join(d, "meta.json"), "w") as f:
        json.dump(meta, f, indent=2)
        f.write("\n")
    with open(os.path.join(d, f"events-{day}.jsonl"), "w") as ev, open(os.path.join(d, f"samples-{day}.jsonl"), "w") as sm:
        def env(i, rec):
            nonlocal seq
            seq += 1
            return {"v": 1, "run": RUN, "seq": seq, "ts": stamp(i), "mono_ns": i * 1_000_000_000, **rec}

        ev.write(json.dumps({"v": 1, "run": RUN, "seq": 1, "ts": stamp(0), "mono_ns": 0, "type": "event",
                             "kind": "start", "version": "0.0.0-synthetic", "boot_id": "boot-synthetic"}, separators=(",", ":")) + "\n")
        wifi = []
        for i in range(ticks):
            for iface in ROLES:
                if states_at(i, iface) is None:
                    continue
                sm.write(json.dumps(env(i, {"type": "sample", **sample(i, iface, states_at(i, iface))}), separators=(",", ":")) + "\n")
            if signal_at and i % WIFI_EVERY == 0:
                wifi.append(env(i, {"type": "wifi", **station("wlo1", signal_at(i))}))
        seq += 1
        ev.write(json.dumps({"v": 1, "run": RUN, "seq": seq, "ts": stamp(ticks - 1), "mono_ns": (ticks - 1) * 1_000_000_000,
                             "type": "event", "kind": "stop", "reason": "synthetic"}, separators=(",", ":")) + "\n")
    if wifi:
        with open(os.path.join(d, f"wifi-{day}.jsonl"), "w") as f:
            f.writelines(json.dumps(r, separators=(",", ":")) + "\n" for r in wifi)


def three_paths(out_root):
    def states(i, iface):
        if 120 <= i < 140 and iface in ("wlo1", "wlo2"):
            return "lan_down"  # both adapters lose the router, the cable is fine
        if 300 <= i < 320:
            if iface == "wlo1":
                return "lan_down"  # one adapter loses the router, the cable loses the ISP hop
            if iface == "eth0":
                return "isp_down"
        if 450 <= i < 470:
            return "isp_down"  # the whole line is down
        return "ok"

    write_session(out_root, "synthetic-three-paths", 500, states)


def router_reboot(out_root):
    def states(i, iface):
        if iface == "wlo2":
            return None  # this fixture has two paths only
        if 100 <= i < 150:
            # The router reboots: the cable loses carrier, Wi-Fi disassociates and comes back
            # while the router still does not answer.
            if iface == "eth0":
                return "link_down"
            return "link_down" if i < 130 else "lan_down"
        if iface == "eth0" and 300 <= i < 460:
            return "link_down"  # the cable is unplugged
        if iface == "wlo1" and 400 <= i < 420:
            return "lan_down"  # a Wi-Fi drop long after the cable went away
        return "ok"

    write_session(out_root, "synthetic-router-reboot", 500, states)


def one_path_wifi(out_root):
    def states(i, iface):
        if iface != "wlo1":
            return None  # one Wi-Fi path only
        if 100 <= i < 140:
            return "wan_down"  # clean: the router and the provider answer in every tick
        if 260 <= i < 280:
            # Mixed: 4 of 20 ticks do not reach the router. The episode is still named wan_down
            # (the nearer state is under a quarter), but 80 % of answers prove nothing (< 95 %).
            return "lan_down" if i < 264 else "wan_down"
        if 480 <= i < 510:
            return "isp_down"  # clean, at a weak signal
        return "ok"

    # Weak from 60 s before the third outage to 60 s after it: the median of its window is -78 dBm.
    write_session(out_root, "one-path-wifi", 620, states, lambda i: -78 if 420 <= i < 575 else -55)


if __name__ == "__main__":
    root = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "testdata", "golden")
    three_paths(root)
    router_reboot(root)
    one_path_wifi(root)
