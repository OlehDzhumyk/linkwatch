# Ethernet telemetry: bad cable, downshift, EEE (spec for task 0221)

Status: accepted by the owner, 2026-12-23: option a for D1 to D5, and step E3 (raw values) is a collector and does not wait. E1 is done (0633). Docs only. Base: c0b2d260.
Step E3 is task [0762](../../tasks/0762-cable-link-modes-and-energy-saving.md) now (open). Task 0221 is blocked and depends on 0762.
Task: [0221](../../tasks/0221-n3-ethernet-phy-telemetry-over-ethtool-netlink.md), with the open items of the dropped task
[0229](../../tasks/0229-n11-ethernet-cable-test-in-check-deep.md) (cable test).
Kernel facts carry a mark [K1]..[K12]: the list with links and dates is section 8.
"Unknown" means that no source was found. "Not checked" means that nobody looked.

**The main result.** Half of 0221 is on master since task 0422: the run stores error counters, speed and
duplex every 10 s. No analysis reads them. The two common home cards limit the gain: a USB `r8152` card
gives no CRC count [K5], and it cannot show a downshift from 1000 Mbit/s [K6]. On `r8169`
it is unknown if the CRC count grows [K4].

## 1. What a user gets

| Case | What the report can say | What it needs |
|---|---|---|
| Bad cable | "The network card received damaged frames when the cable path failed. Check the cable, the router port and the network card." | a card that fills `rx_crc_errors` |
| Downshift | "The link runs at 100 Mbit/s, but both sides offer 1000. Check the cable." | both lists of offered speeds, and the true speed |
| EEE flaps | "The link was lost 4 times while Energy Efficient Ethernet was active. Turn it off for one day as a test." | EEE state from the driver |

What the common cards give (driver code, not a test on hardware):

| Card | CRC count | Downshift | EEE state |
|---|---|---|---|
| `r8169` (PCI) | **unknown**. The driver counts a damaged frame when the chip delivers it, but by default it does not set the "accept error frames" bits [K4] | yes: the PHY driver reads the true speed from a register [K7] | yes [K8] |
| `r8152` (USB) | **no**. The driver never fills the field, so the file shows 0 [K5] | **no** from 1000 Mbit/s: the driver calculates the speed from the two lists, so they always agree [K6]. From 2500 and above: the drop is visible, but the shown speed can be wrong | yes [K8] |
| `e1000e`, `igc` (Intel) | yes [K9] | not checked | yes; `e1000e` calls its value a "best-guess" [K8] |
| `bcmgenet`, `macb` | yes [K9] | not checked | not checked |
| Other USB cards | not checked in full | not checked | not checked |

So **a count of 0 is never "the cable is good"**. A CRC count also sees one direction only: frames that
come to this host. Damaged frames to the router are counted in the router, and we do not see them.

## 2. Sources

"Unit" = `deploy/linkwatch.service` as it is now: `AF_NETLINK` is allowed, `ProtectKernelTunables` makes
`/sys` read-only, `PrivateNetwork` is not set, and `CAP_NET_ADMIN` is there for Wi-Fi scans.

| Source | Fields | Right under the unit | Kernel | Cost | On master |
|---|---|---|---|---|---|
| sysfs `statistics/` | `rx_crc_errors`, `rx_errors`, `rx_dropped` and the `tx_` pair [K1] | none: read only | 2.6.12 [K1] | in the 53 to 56 ms processor time per hour of 0422 | yes, `crates/lw-sense/src/run_counters/link.rs` |
| sysfs `speed`, `duplex`, `carrier_changes` | as named | none | 2.6.33; 3.15 [K1] | same read | yes, same file |
| rtnetlink events | carrier up and down at kernel time | none | not checked | events, no poll | stored (task 0421), not analyzed |
| ethtool netlink `LINKMODES_GET` | offered speeds of both sides, autonegotiation, speed [K2] | none: no admin flag [K3] | 5.6 [K10] | one request in 60 s; not measured | no |
| ethtool netlink `EEE_GET` | EEE active, enabled [K2] | none [K3] | 5.7 [K10] | one request in 60 s; not measured | no |
| ethtool netlink `LINKSTATE_GET` | why the link is down, optional [K2] | none [K3] | 5.6; the reason 5.9 [K10] | - | no; **not used**: drivers may omit it |
| ethtool netlink `STATS_GET` | MAC counters | none [K3] | 5.13 [K10] | - | no; **not used**: `r8169` does not fill the CRC field there, and `r8152` has no such function [K5] |
| driver-private counters (`ethtool -S`) | `rx_errors`, `align_errors` on both Realtek drivers [K5] | none [K3] | not checked | - | no; **not used**: the values need an `ioctl`. The workspace forbids `unsafe`, and the names have no common meaning |
| ethtool netlink `CABLE_TEST_ACT` | state of each pair, sometimes the distance [K2] | `CAP_NET_ADMIN` [K3]; the unit has it | 5.8 [K10] | **stops the link** | no |

- The kernel can be built without ethtool netlink (`ETHTOOL_NETLINK`, default yes [K10]). Then the family
  is absent, and all its fields are unknown.
- A request wakes a card that is in runtime sleep [K3]. So we ask only while the link is up.
- An unsupported request returns `EOPNOTSUPP`. We stop that request until the card changes.
- Each request has a timeout of 2 s, in the counter thread, not in the probe loop.

**macOS and Windows.** `run_counters` reads Linux files only. For all fields of this document the
behaviour is "not known": no source was checked. The three new signal names of section 3.3 carry this value.

## 3. Data

### 3.1 New fields

Two optional fields in `LinkCounters` (`crates/lw-model/src/model/run_counters.rs`), record `Counters`:

| Field | Meaning | Not written when |
|---|---|---|
| `common_max_mbps` | the highest speed that **both** sides offer | autonegotiation is off, a list is empty, the link is down, or the request failed |
| `eee_active` | the driver says that EEE is in use on this link | the driver has no EEE function, the link is down, or the request failed |

- The values are on the first line after each 60 s poll, not on each 10 s line. The reader keeps them for 120 s.
- There is no field `downshift`. The rule compares two raw numbers in the core. A stored `false` would be
  wrong on `r8152`.
- There is no `rx_frame_errors` field. The two Realtek drivers do not fill it [K5], and it costs 0.18 MB per day.
  This is replaced: task 0686 (planned, not built) stores `rx_frame_errors`.
- Nothing is written for a Wi-Fi path, on macOS and Windows, or on a kernel without the family. Such a line
  has the same bytes as today. A failed request adds its name to `not_seen` one time for each run.

### 3.2 Compatibility and size

- An old reader ignores both fields. No step of `v` ([CONTRACTS.md](../CONTRACTS.md) "Session format").
- An old session has no fields: all rules of section 4.3 and 4.4 stay silent. Rule 4.1 also works on
  sessions since 0422, because the counters are there.
- `testdata/compat/session-fields.txt` gets two names. The redaction of the evidence bundle passes numbers and
  booleans already (`crates/lw-store/src/evidence/redact.rs`).

| Item | Calculated size, one Ethernet path |
|---|---|
| Plain | 42 bytes × 1440 = 0.06 MB per day: 0.05 % of the 120.6 MB day of ROADMAP §9 |
| Compressed, ratio 11.7 | about 5 kB per day |
| Analyzer memory, error spans | 24 bytes for each run of bad intervals. A good cable: 0. Worst case (each second interval is bad): 0.10 MB per day, 3.1 MB in 30 days |
| Analyzer memory, speed and EEE | the current state and one span for each change: below 1 kB on a stable link |

The limit of the 60-day test is 55 000 kB of growth in 30 days, and task 0615 measured 42 744 kB. The worst
case uses 3.1 of the 12.3 MB that are free.

### 3.3 Signal names

[platform-signals.md](platform-signals.md) section 2.3 asks for three things from each new reader:

| Signal | Linux | macOS, Windows | M18 line |
|---|---|---|---|
| `nic_errors` | yes | not known | missing: no effect on the verdict or on Observer Trust |
| `link_modes` | yes | not known | missing: the finding is absent, and the report says "not read" |
| `eee` | yes | not known | missing: the note is absent |

The signal says that the platform has a source. It does not say that the card fills it.

## 4. Rules

All limits are engineering estimates. No recorded session with a bad cable exists, so step E7 must check them.

| Limit | Value | Reason |
|---|---|---|
| `NIC_ERRORS_MIN` | 3 in one 10 s interval | one damaged frame can destroy one probe. An outage needs several lost probes. One or two errors are noise |
| Window | 30 s before to 15 s after | the window that all host facts use (`stages/windows.rs`) |
| `NIC_TRUST_MIN_INTERVALS` | 3 bad intervals in 1 h | one burst can come from a moved plug; three are a pattern |
| `DOWNSHIFT_MIN_POLLS` | 2 polls in sequence (60 s) | the first poll can see a negotiation that is not complete |
| `EEE_NOTE_MIN_LOSSES` | 3 short carrier losses in 24 h | one loss is a pulled cable |
| `EEE_SHORT_LOSS_S` | 10 s | a longer loss is a pulled cable or a router that starts. The usual time of a new negotiation was not checked |

### 4.1 A clean interval

An error count is evidence only if its 10 s interval is **clean**. Lines 1 to 3 exist in `run_counters.rs`.

| # | Case | Result |
|---|---|---|
| 1 | First sample after the start (the counter runs since boot) | no value |
| 2 | Counter lower than before (driver reset, counter reset) | no value |
| 3 | Another interface index (card replaced or plugged in again) | no value |
| 4 | `carrier_changes` grew, or is unknown, in this interval or in the one before | not clean: a new negotiation can damage frames |
| 5 | A `SuspendGap` or a driver reset is in the interval or in the 60 s before it | not clean |
| 6 | All others, with `rx_crc_errors` ≥ `NIC_ERRORS_MIN` | a **bad interval** |

A reset between two samples can also give a value that is too low (3 before, 5 after: we see 2). It is never too high.

### 4.2 Cause `nic_errors`

Lines are read from the top. The first match decides. "Bad" = a bad interval of 4.1 on the **same** path touches the window.

| # | Incident on an Ethernet path | Result |
|---|---|---|
| 1 | No bad interval, or the counter is absent | nothing. Not "the cable is good" |
| 2 | Another path failed at the same time | nothing: the router is the common part |
| 3 | A router restart, "WAN down" or a router log event is near | nothing |
| 4 | The path state is not `lan_down` (the router answered) | nothing: the fault is behind the cable |
| 5 | The carrier was lost near | `carrier_loss` stays the only cause. Its text already names cable, port and card |
| 6 | Bad, and another comparable path was fine | cause `nic_errors`, confidence **high** |
| 7 | Bad, and no other path to compare | cause `nic_errors`, confidence as today (**low**) |

- An incident on a Wi-Fi path never reads the Ethernet counter.
- The cause does **not** contradict a host suspect. The task text says that it does, "like `carrier_loss`". But
  the network card is a part of the measuring host: a failing card can give CRC errors and a driver reset.
- The attribution stays `network`. The verdict does not change: with a second path that is fine it is `wired_problem`. This label must not send the user to
  the provider. So the text says "cable, router port or the network card of this device", and the provider
  request of the support pack never quotes the incident.

### 4.3 Observer Trust and `f_nic_downshift`

| # | Input | Result |
|---|---|---|
| 1 | At least `NIC_TRUST_MIN_INTERVALS` bad intervals in 1 h | **caution**, `t_nic_errors` |
| 2 | Half duplex in 2 samples in sequence | **caution**, `t_nic_half_duplex` |
| 3 | `speed_mbps` below `common_max_mbps` in `DOWNSHIFT_MIN_POLLS` polls, same interface index, no carrier change between them | finding `f_nic_downshift` and **caution**. No incident |
| 4 | The router offers only 100 Mbit/s | nothing: this is not a cable fault |
| 5 | `common_max_mbps` or the speed is absent | nothing; the report says "not read" |

Never **polluted** (decision D3). The task text asks for `polluted` from a number of errors per hour. This breaks
two of its own scenarios:

- Scenario 1 asks for high confidence, but `polluted` limits each network result to medium (rule M10).
- Scenario 4 asks for no change to Wi-Fi, but with several measuring points `polluted` removes the whole point
  from the support pack, also its Wi-Fi path.

### 4.4 Note `n_eee_active`

| # | Input | Result |
|---|---|---|
| 1 | Cause `carrier_loss`, EEE active in the last value before the loss (at most 120 s old), at least `EEE_NOTE_MIN_LOSSES` losses of at most `EEE_SHORT_LOSS_S` in 24 h | note `n_eee_active` on these incidents |
| 2 | A loss while another path failed, or near a router restart or a suspend | does not count |
| 3 | EEE state unknown or not active | nothing |

The note is not a cause, and it changes no confidence. EEE is active on many good links. The kernel has settings
for boards where EEE is broken [K8], so the fault exists. How often it exists on home cards is **unknown**.
The text shows the command `ethtool --set-eee <if> eee off`. linkwatch never changes the setting.

### 4.5 The scenarios

| Scenario | Lines | Result |
|---|---|---|
| 1. CRC burst, 3 s loss on Ethernet, Wi-Fi fine | 4.1 #6, 4.2 #6 | `network`, high, `wired_problem`, cause `nic_errors` |
| 2. 100 Mbit/s, both sides offer 1000 | 4.3 #3 | finding and caution, no incident |
| 3. Negative: router restart, both paths `lan_down`, carrier drops | 4.1 #4, 4.2 #2 | `router_problem`, cause `router_reboot`; `nic_errors` is not set. With only the Ethernet path: 4.2 #3 and #5 |
| 4. Negative: CRC on Ethernet, loss on Wi-Fi only | 4.3 #1 | the Wi-Fi incident is unchanged. Ethernet answered, so it stays comparable. Trust shows the errors if they repeat |
| 5. EEE flaps, 4 in a night | 4.4 #1 | `carrier_loss` and the note |
| 6. Negative: first sample, reset, resume, new card | 4.1 #1 to #5 | nothing |

## 5. The cable test

The test takes the link down, and the kernel negotiates again after it [K11]. How long this takes is
**unknown**; the time depends on the PHY. In the drivers that were read, only these PHY drivers have the test:
Marvell, Micrel, BCM54140, Qualcomm AT803x, Motorcomm and Realtek RTL8224 [K12]. `r8152`, `e1000e` and `igc` do
not use the PHY library, and the PHYs of `r8169` have no test function. **So most home cards probably cannot do it.**

| Question | Rule |
|---|---|
| Who starts it | Only a person, in a terminal: `linkwatch check --deep --cable <if>`. The program then asks "The link stops for some seconds. Continue?". `--yes` is not offered |
| Who never starts it | The service, the start check, the web page, a timer, an alert. The service has `CAP_NET_ADMIN`, so the kernel does not stop it. The protection is the code: only the CLI crate calls the function, and a test checks this |
| Right | Root or `CAP_NET_ADMIN`. Without it: "needs root", no request |
| During a recording | Refused. The command takes the lock `<data_dir>/.lock` and holds it until the link is back. If the lock is in use: "stop the monitor first". No `--force` |
| A recording with another data directory | We cannot see it. It shows a carrier loss, a `lan_down` incident and the cause `carrier_loss`. The question text says this |
| The SSH session uses this cable | The session stops. The question names the interface and says this |
| The card cannot test (`EOPNOTSUPP`) | Info, not a fault. The kernel answers before it touches the link [K11] |
| Wi-Fi interface | Skipped |
| Timeout | 30 s, then "no result". Engineering estimate |
| Result | Each pair: good, open, short, or unknown. The distance only if the driver gives it [K2]. No statement about its accuracy: no source |

## 6. Build plan

The coordinator gives the task ids. Task 0600 changes the same analyzer files: do not build E2, E4 or E5 in
parallel with it. "HW" = needs hardware.

| Step | Work | Size | Fails on master, passes after | Files | HW |
|---|---|---|---|---|---|
| E1 | `check`: an absent CRC file is "not read", not 0. A count of 0 says "some cards do not count errors" | xs | a temp tree without `rx_crc_errors`: master prints 0 and OK | `crates/lw-check/src/{host,text/host}.rs` | no |
| E2 | The analyzer reads `Counters`: clean intervals, bounded spans, `t_nic_errors`, `t_nic_half_duplex` | m | rows for 4.1 and 4.3 #1, #2: master has no reason. Test: the spans of 60 days stay below the size in 3.2 | `crates/lw-core/src/analyze/{ingest,engine}.rs`, `stages/observer.rs`, new `stages/nic.rs` | no |
| E3 | One generic netlink socket in `lw-sense/src/genl/`; ethtool `LINKMODES_GET` and `EEE_GET`; the two fields | m | synthetic replies give the two values; an empty peer list and `EOPNOTSUPP` give none. The Wi-Fi tests pass unchanged | `crates/lw-sense/src/{genl,ethtool}/**`, `wifi/netlink*`, `run_counters/**`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-run/src/counters_task.rs`, `testdata/compat/` | parser no; **real reply: yes** |
| E4 | `f_nic_downshift` and `n_eee_active` | s | rows for 4.3 #3 to #5 and 4.4 | `crates/lw-core/src/analyze/{detect,attribution/**}`, `stages/` | no |
| E5 | The fact and the confidence of 4.2, with the evidence text `a_nic_errors` | s | scenario 1: master gives medium and no evidence line. Scenarios 3 and 4 have the same result before and after | `crates/lw-core/src/analyze/{attribution/**,stages/facts.rs}` | no |
| E6 | All surfaces in one task: cause value `nic_errors`, bindings, web page EN and UK, Markdown, support pack, advice, alerts, signal names, docs, `dist` | m | the agreement table has a row for `nic_errors`; each new code has Ukrainian text; the provider request does not quote the incident | `crates/lw-core/src/{analyze/attribution.rs,verdict/**}`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/**`, `src/web/ui/**`, docs | no |
| E7 | Hardware check: does `rx_crc_errors` grow on `r8169`; true `r8152` values; limits of section 4 | s | a table of measured values replaces the "unknown" cells of section 1 | this file | **yes**: a damaged cable and each card |
| E8 | Cable test, only if D5 = b | m | a parser row for open pair and for `EOPNOTSUPP`; a held lock refuses; a test finds no caller outside the CLI | `crates/lw-sense/src/ethtool/cable.rs`, `crates/lw-check/src/`, `src/main.rs`, `src/cli/` | **yes**: a PHY from section 5 |

- Order: E1, E7, then E2, E3, E4, E5, E6. **E7 can stop the rest of the CRC rule**, so it is early. It needs no
  new code: the counters are in sysfs and in the session.
- E6 is the only task with UI and `dist` changes. A new value of `NetworkCause` breaks the type check of
  `src/web/ui/src/report.ts` until the page knows it, so the value comes in E6, not in E5.
- E2 to E5 add new `Msg` codes with English text. Until E6 the Ukrainian page has no text for them. So merge
  E2 to E6 before one release.
- Old readers and the new cause: `NetworkCause` has no value for "other". No code that reads a stored report
  back was found: the server makes each report from the session. An external program that reads the JSON report can fail.

## 7. Decisions for the owner

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | Build now? | a) only E1 and E7. Then decide. b) E1 to E7 now. c) nothing | **a**. The CRC rule has no value on `r8152` and an unknown value on `r8169`. A test with a damaged cable answers this. E1 removes a wrong "OK" that exists today |
| D2 | Session format: two optional fields `common_max_mbps` and `eee_active` | a) yes, no version step. b) no: only the counters of 0422 | **a**, together with E3. The cost is 0.05 % of a day. Without them there is no downshift finding and no EEE note |
| D3 | Can a bad cable make Observer Trust `polluted`? | a) no, `caution` only. b) yes, above a number of errors per hour | **a**. `polluted` also removes good Wi-Fi evidence and limits the cable incident to medium confidence |
| D4 | Does `nic_errors` count against a suspect in the host? | a) no. b) yes, as `carrier_loss` does | **a**. The card is a part of the host. With b, a failing card could change a host fault into a network fault |
| D5 | The cable test | a) not now. b) step E8 | **a**. Most home cards probably cannot do it, and it stops the link. The advice "try another cable" costs less |

## 8. Sources

All were read on 2026-12-22. "master" = Linux master of that day (Makefile: 7.4.0). Paths are links into
[torvalds/linux](https://github.com/torvalds/linux). Older kernels can differ: drivers were read on master only.

| Mark | Source |
|---|---|
| K1 | [sysfs-class-net-statistics](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-net-statistics), [sysfs-class-net](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-net): fields and first versions |
| K2 | [ethtool-netlink.rst](https://github.com/torvalds/linux/blob/master/Documentation/networking/ethtool-netlink.rst): messages and optional attributes |
| K3 | [net/ethtool/netlink.c](https://github.com/torvalds/linux/blob/master/net/ethtool/netlink.c): only the cable tests of the requests here have `GENL_UNS_ADMIN_PERM`; `ethnl_ops_begin` wakes the device. [ioctl.c](https://github.com/torvalds/linux/blob/master/net/ethtool/ioctl.c): `ETHTOOL_GSTATS` needs no right |
| K4 | [r8169_main.c](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/realtek/r8169_main.c): `rtl8169_check_rx_desc_error` counts; `rtl_set_rx_config_features` sets `AcceptErr` only with `NETIF_F_RXALL`. If the chip still reports a damaged frame without it: unknown |
| K5 | Same file, `rtl8169_get_eth_mac_stats`, `rtl8169_gstrings`; [r8152.c](https://github.com/torvalds/linux/blob/master/drivers/net/usb/r8152.c), `rtl8152_gstrings`; no write to `rx_crc_errors` in it |
| K6 | `r8152.c`, `rtl8152_get_link_ksettings`; [mii.c](https://github.com/torvalds/linux/blob/master/drivers/net/mii.c), `mii_ethtool_get_link_ksettings`: speed from `advertising & lp_advertising` |
| K7 | [realtek_main.c](https://github.com/torvalds/linux/blob/master/drivers/net/phy/realtek/realtek_main.c), `rtlgen_decode_physr`; [phy-core.c](https://github.com/torvalds/linux/blob/master/drivers/net/phy/phy-core.c), `phy_check_downshift`: the kernel uses the same comparison and writes "check cabling" to its log |
| K8 | `get_eee` in `r8169_main.c`, `r8152.c`, [e1000e](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/e1000e/ethtool.c), [igc](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/igc/igc_ethtool.c); [net/ethtool/eee.c](https://github.com/torvalds/linux/blob/master/net/ethtool/eee.c); `phy-core.c`, `of_set_phy_eee_broken` |
| K9 | [e1000e netdev.c](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/e1000e/netdev.c), [igc_main.c](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/igc/igc_main.c), [bcmgenet.c](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/broadcom/genet/bcmgenet.c), [macb_main.c](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/cadence/macb_main.c): each fills `rx_crc_errors` |
| K10 | `include/uapi/linux/ethtool_netlink.h` at the tags v5.6, v5.7, v5.8, v5.9, v5.12 and v5.13 ([v5.8](https://github.com/torvalds/linux/blob/v5.8/include/uapi/linux/ethtool_netlink.h)): first tag with each message. [net/Kconfig](https://github.com/torvalds/linux/blob/master/net/Kconfig), `ETHTOOL_NETLINK` |
| K11 | [phy.c](https://github.com/torvalds/linux/blob/master/drivers/net/phy/phy.c), `phy_start_cable_test` |
| K12 | Files in [drivers/net/phy](https://github.com/torvalds/linux/tree/master/drivers/net/phy) with `.cable_test_start`: `marvell.c`, `micrel.c`, `bcm54140.c`, `qcom/at803x.c`, `motorcomm.c`, `realtek/realtek_main.c` (RTL8224). Not in `broadcom.c`, `smsc.c`, `microchip.c`. Other files: not checked |

Not checked: any real card, macOS and Windows sources, the time of a cable test, vendor drivers outside the
kernel tree (for example `r8168`).
