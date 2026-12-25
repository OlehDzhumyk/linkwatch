# Fault lab: overview

The specification is [design/fault-lab.md](design/fault-lab.md) (accepted by the owner, 2026-12-23): the score, the truth
file, the fault table, the levels, safety and the steps (tasks 0740 to 0748). Nothing is built: 0740 to 0746 are open, 0747 and 0748 are blocked.
This file keeps the names of the four concepts of 2026-12-08, because other documents use them, and
the details of the real router host, which the specification does not repeat.

| Concept | Where it is now |
|---|---|
| 1: a second Linux host as the router | Level (d) of the specification; details below |
| 2: network namespaces on one host | Level (b), the recommended first level; simulated Wi-Fi is level (c) |
| 3: observer load generator | Specification, sections 5.2 and 5.3 |
| 4: truth timeline and score | Specification, sections 2 to 4 |

## Details of concept 1: the real router host

Both paths of the measuring host go through the second host:

```
measuring host --Ethernet--> second host --uplink--> home router --> provider --> internet
measuring host --Wi-Fi-----> (access point on the second host)
```

- The second host routes: NAT (nftables), DHCP and DNS (dnsmasq), Wi-Fi access point (hostapd).
- Faults that the namespaces cannot make: `hostapd_cli deauthenticate`, low transmit power
  (`iw ... txpower`), a channel switch, a restart of all router services together.
- Both paths must use the second host. If only Ethernet uses it, the two paths are on different
  networks, and the Wi-Fi vs router separation is not valid ([LIMITS.md](LIMITS.md)).
- A built-in Intel radio can run an access point only on the channel of its own uplink and often only
  on 2.4 GHz. A USB adapter with AP mode is more reliable.
- Other load on the second host adds router noise.
- Physical needs: one cable between the two hosts; maybe one USB Wi-Fi adapter.
- Later option: OpenWrt x86 in a VM bridged to the Ethernet port, for real router firmware
  (a VM reboot is a real router reboot).

## Known tools

- Wrappers of `tc netem`: `tcconfig` (`tcset`), Shopify `comcast`, Pumba (containers). The lab calls `tc` directly.
- Not a fit: Toxiproxy (TCP only, no ICMP); Facebook ATC and WANem (old or archived).
