# Fault lab: concepts (after 1.0)

Status: concept only. Owner 2026-12-08: not accepted for 1.0; think it over after 1.0.
No task depends on this file. It extends "How to test what is not tested yet" in
[FAILURE-SCENARIOS.md](FAILURE-SCENARIOS.md).

## Goal

Measure the accuracy of linkwatch against known truth. Today the golden fixtures check that a
result does not change; nothing checks that a result is correct for a fault whose place and time
are known. A fault lab injects faults at a known segment and time, records that truth, and scores
the linkwatch verdicts against it.

## Concept 1: a second Linux host as the router of the measuring host

Topology (both paths of the measuring host go through the second host):

```
measuring host --Ethernet--> second host --uplink--> home router --> provider --> internet
measuring host --Wi-Fi-----> (access point on the second host)
```

- The second host routes: NAT (nftables), DHCP and DNS (dnsmasq), Wi-Fi access point (hostapd).
- Faults per segment:
  - Ethernet LAN: `tc netem` loss, delay, jitter; `ip link set down` (link down).
  - Wi-Fi: `hostapd_cli deauthenticate`, low transmit power (`iw ... txpower`), channel switch,
    `tc netem` on the access point interface.
  - Router: stop all router services together (router reboot); stop dnsmasq (DNS failure).
  - "Provider line": `tc netem` or link down on the uplink.
- Both paths must use the second host. If only Ethernet uses it, the two paths are on different
  networks, and the Wi-Fi vs router separation is not valid ([LIMITS.md](LIMITS.md)).
- Limits: double NAT (linkwatch sees the home router as the provider hop); a built-in Intel radio
  can run an access point only on the channel of its own uplink and often only on 2.4 GHz, so a
  USB adapter with AP mode is more reliable; CI load on the second host adds some router noise.
- Physical needs: one cable between the two hosts; maybe one USB Wi-Fi adapter.
- Later option: OpenWrt x86 in a VM bridged to the Ethernet port, for real router firmware
  (a VM reboot is a real router reboot).

## Concept 2: network namespaces on one host

Namespaces with veth pairs: monitor -> router (DHCP, DNS) -> provider -> internet; `tc netem` and
link down per segment. It needs root, so it runs on the lab host or in a privileged CI job. It
touches no real interface. Wi-Fi can be emulated with `mac80211_hwsim` and hostapd (nl80211 events,
weak signal, deauth), but that is emulation, not real radio.

## Concept 3: observer load generator

Faults of the measuring host itself, to prove that linkwatch does not blame the network for them:
CPU at 100 %, memory pressure, slow disk, `kill -STOP` of the monitor (watchdog), clock step,
heavy traffic on the same link (the speed-test rule, bufferbloat). The rule "no subprocesses"
applies to the product, not to this test harness.
The product itself makes no faults. Its planned load test between two own devices
([design/load-and-pair-tests.md](design/load-and-pair-tests.md), draft) can be the "heavy traffic" here; its
stored start, end and rate are a known truth for the scorer of concept 4.

## Concept 4: truth timeline and score

- The scenario runner writes one JSONL line per fault: start, end, segment, kind.
- A scorer reads the truth file and a recorded session, and gives per scenario: the expected
  layer verdict and attribution, the given one, time to detect, false blame of the network for an
  observer fault. This score is the main value of the fault lab.
- Scenarios can become golden fixtures with an `expect.json` from the truth file.

## Known tools

- `tc netem` (the base of most WAN emulators); wrappers: `tcconfig` (`tcset`), Shopify `comcast`,
  Pumba (containers).
- hostapd and `hostapd_cli` for controlled Wi-Fi faults on real radio.
- Mininet-WiFi and `mac80211_hwsim`: emulation only.
- Not a fit: Toxiproxy (TCP only, no ICMP); Facebook ATC and WANem (old or archived).

## Rough size

4-5 tasks, about 2 waves: router on the second host (S-M); access point and Wi-Fi faults (M);
scenario runner with truth file (M); scorer and accuracy report (M); later OpenWrt VM (S-M).
Order: concepts 1 (Ethernet first), 4 and 3; then the access point; namespaces (2) for CI.
