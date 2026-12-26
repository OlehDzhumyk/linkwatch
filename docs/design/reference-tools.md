# Reference tools: which programs can verify linkwatch?

Status: **draft for the owner, 2026-12-23**. No code exists for it. Nobody ran the session of section 5.
Marks: **V** = I read the primary source on 2026-12-23 (list: section 9). **2nd** = second-hand. **NC** = not checked. **E** = my estimate, not a measurement.

## 1. The answer

1. **For numbers:** `tcpdump` on the same computer is the best witness. It records the same packets that linkwatch sends. So each RTT, each lost echo, each DNS query and each TCP connect can be compared one by one.
2. **For the verdict** ("which layer failed"): no measurement program can prove it. Only a **known cause** can: you make the fault, so you know the truth. This is the [fault lab](fault-lab.md).
3. **For Wi-Fi radio values:** most programs read the same kernel value again. If they agree with linkwatch, this proves our parser and nothing more.
4. **Smallest set:** `tcpdump` with `tshark`, `irtt`, `iperf3`, `tc netem`. All four are free. They need a second computer on a cable, and root on the computers.

## 2. Three classes of trust

| Class | Meaning | What an agreement proves |
|---|---|---|
| **R** reference | Another method, documented, maintained. It sees the event at another point, or it makes the event. | The number is right, within the stated limit. |
| **S** second opinion | Its own packets or its own algorithm, on the same path. | No large error. A small difference can be real. |
| **K** same kernel value | It reads the same counter or the same netlink field. | Our parser and our units. **Not** the measurement. |

A tool can be R for one value and S for another value.

## 3. Values and their references

Names in commands: `IF` = the interface, `GW` = the router, `T` = the internet target, `SRV` = your second computer. linkwatch runs only on Linux today, so the session is on Linux. The column "Other systems" is for later.

### 3.1 Delay, loss, DNS, TCP

How linkwatch measures: one echo of 44 bytes (IPv4 total) per tick and target, one new socket per echo, bound to the interface. The time is from before the send call to after the read in user space (`crates/lw-sense/src/probe/icmp.rs`). A reply after 900 ms is a loss (normal profile).

| Value | Reference and class | What it measures in fact | Exact command | Expected difference and reason | Other systems |
|---|---|---|---|---|---|
| RTT to gateway, ISP hop, internet | **R** `tcpdump` | The time between the kernel stamps of the same request and reply. | `tcpdump -i IF -n -s 128 -w a.pcap 'icmp or udp port 53 or tcp port 443'` (443: use the port of your TCP target), then `tshark -r a.pcap -Y icmp.resptime -T fields -e frame.time_epoch -e ip.src -e icmp.seq -e icmp.resptime` | linkwatch is higher, never lower: it adds our send call, the queue of the interface and our wake-up. Without load < 1 ms (E). | macOS: `tcpdump`. Windows: Wireshark, or `pktmon` (in the system) |
| the same | **S** `irtt` | UDP round trip to **your own** server. Other packets, other protocol. | `irtt server` on `SRV`; `irtt client -i 1s -d 30m -o i.json SRV` | Its manual says: some tens to some hundreds of µs above `ping`. | all three |
| the same | **S** `fping`, `ping` | Echo with their own packets of 84 bytes. | `fping -I IF -D -l -p 1000 -t 900 GW T`; `ping -I IF -D -O -i 1 T` | Medians agree, single values do not: another moment. `ping` uses the kernel receive stamp, so it is a little lower. | macOS `ping`: read section 8 first |
| Loss | **R** `tcpdump` | Whether the reply came to this computer. | as above; `-Y icmp.no_resp` lists requests without a reply | Zero, except replies later than 900 ms: `tcpdump` sees them, linkwatch counts no answer. | as above |
| Loss by direction | **S** `irtt` | Loss up and loss down, counted by the server. | as above (`--stats=both` is the default) | linkwatch has no direction. `irtt` can say more than linkwatch. | all three |
| Jitter | **S** `irtt` (IPDV) | The difference of the delay of consecutive packets. | as above | **No comparison is possible.** linkwatch stores no jitter of the network. It has RTT percentiles only. RFC 3393 avoids the word "jitter" because it has two meanings. | – |
| DNS time | **R** `tcpdump` | Time from query to response on the interface. | `tshark -r a.pcap -Y dns.time -T fields -e frame.time_epoch -e ip.src -e dns.time -e dns.flags.rcode` | linkwatch is higher by < 1 ms (E). | as above |
| DNS answer | **S** `dig`, `kdig` | A complete, independent resolver client. | `dig @SERVER NAME A -u +tries=1 +timeout=1 +noedns` | The code (NOERROR, NXDOMAIN) is equal. The addresses can differ: CDN. The second query is faster: cache. | macOS has `dig` |
| TCP connect time | **R** `tcpdump` | SYN to SYN-ACK (or to RST) of the same connection. | `tshark -r a.pcap -Y "tcp.flags.syn==1" -T fields -e frame.time_epoch -e ip.src -e ip.dst -e tcp.stream` and subtract | linkwatch is higher by < 1 ms (E). Do not use `tcp.analysis.initial_rtt`: it also contains our own ACK (2nd). | as above |
| Path MTU | **S** `tracepath`, `ping -M probe` | `tracepath`: UDP, and the size that the routers report. `ping`: one size, "do not fragment". | `tracepath -n T`; `ping -I IF -M probe -s 1472 -c 3 T` | Equal, if the router sends "fragmentation needed". linkwatch tests six fixed sizes, so it can give a lower size than the true one. | macOS: `ping -D -s 1472`; Windows: `ping /f /l 1472` |

Comparable, but easy to do wrong:

- `net` in a session line is the **median of all internet targets** (`MultiResult`), not one echo. For the comparison, configure **one** internet target.
- The random token of the echo is not in the session file. Match by address and time: the last request to this address before the `ts` of the sample line.
- `mtr` and SmokePing are also **S**. `mtr` warns in its own manual that some routers give ICMP a low priority, so loss at a middle hop is often not real. SmokePing runs `fping` (default 20 pings in 300 s): good for weeks, too coarse for one hour.

### 3.2 Load: speed and bufferbloat

| Value | Reference and class | What it measures in fact | Exact command | Expected difference and reason | Other systems |
|---|---|---|---|---|---|
| Download speed | **R** `iperf3` with your own server | TCP payload per second, read at the receiver. | `iperf3 -s` on `SRV`; `iperf3 -c SRV -R -t 8 -O 2 --bind-dev IF -J` | Up to ±10 % (E). Both use one TCP stream and count payload. Reasons: warm-up, congestion control, CPU of the server. | macOS yes. Windows: not officially supported |
| Internet speed | **S** `ndt7-client`, `networkQuality` | ndt7: one TCP stream to M-Lab. `networkQuality`: many streams. | `ndt7-client -format json`; `networkQuality -s -c` | Not equal by design: another server, another number of streams. Terms and privacy: [upload-test.md](upload-test.md) section 2. | ndt7: all. `networkQuality`: macOS |
| Bufferbloat | **S** `flent`, `crusader`, `networkQuality` | Delay **during** load, with upload and download. | `flent rrul -p all_scaled -l 60 -H SRV` (NC: options); `crusader` with its own server | Not comparable as a number. linkwatch only compares its internet median under load with idle + 100 ms. Compare only yes or no. | `crusader`: all |

`networkQuality` gives "round trips per minute" (an IETF draft, not a standard yet). It is not a delay in ms at the gateway.

### 3.3 Wi-Fi

| Value | Tool and class | What it measures in fact | Exact command | Expected difference and reason |
|---|---|---|---|---|
| Signal, rate, retries, failed frames | **K** `iw`, `wavemon`, `wpa_cli` | The same nl80211 fields that linkwatch reads. | `iw dev IF station dump` | Zero in the same second. A signal can change by some dB between two reads. |
| Busy channel | **K** `iw` | The same survey counters of the driver. | `iw dev IF survey dump` | Zero, if you use the difference of two reads. Some drivers give no value. |
| Scan list | **K** `iw` | The same kernel cache. | `iw dev IF scan dump` | Zero. **Do not** run `iw dev IF scan`: a scan leaves the channel and changes the measurement. |
| Roaming, disconnects | **K** `iw event -t` | The same multicast events. | `iw event -t` | Equal count, equal second. |
| Retries, beacons, busy air | **R (weak)** a second radio in monitor mode: Kismet, or `tcpdump -I` | The frames in the air, with the retry bit. | Kismet: `source=IF2:channel_hop=false,channel=N` | The second radio is at another place. It misses frames and hears others. Compare the trend, not the count. |
| Signal, the other direction | **S** an access point with OpenWrt | How the access point hears the computer. | on the access point: `iw dev IF station dump` | Not equal: other transmitter, other antenna. A step at the same time supports a real change. |

Exact `iw` subcommands other than `station dump`: NC. The source site refuses automatic readers, and the manual only says "use `iw help`".

- **Never use the measuring radio in monitor mode.** The `tcpdump` manual says that the adapter can lose its network. On one driver, monitor mode also changes power save ([measurer-quality.md](measurer-quality.md)). Use a second adapter. Kismet needs root.
- `tx_retries` counts MPDUs, and `tx_packets` counts MSDUs (`nl80211.h`). A percentage "retries / packets" has two different units. No tool that reads these fields can repair it.
- macOS Wireless Diagnostics gives a report for a person, not a series of values. Not useful as a reference.

### 3.4 Link, host, clock

| Value | Tool and class | Exact command | Expected difference and reason |
|---|---|---|---|
| Interface counters | **K** `ip -s link`, `ethtool -S`, `nstat` | `ethtool -S IF`; `nstat -as` | Zero for the same counter. `ethtool -S` also shows counters of the driver; the names differ between drivers. |
| Packet counts | **R (weak)** `tcpdump` | a capture without a filter | `tcpdump` can lose packets itself. It prints "dropped by kernel". |
| Carrier | **K** `ip -ts monitor link`. **R**: you pull the cable | `ip -ts monitor link` | Equal events. The cable that you pull is a known cause. |
| Late ticks | **R** `tcpdump` | the time between two requests in `a.pcap` | A tick is "late" above 1.5 periods. The capture must show the same gap. |
| Timer and scheduler delay | **S** `cyclictest`, `rtla timerlat`, `perf sched` | `cyclictest --policy=other --default-system -i 1000 -D 60` | Not the same quantity: linkwatch sees delays of 0.5 s and more, these tools see µs. They explain a late tick. |
| CPU | **K** `mpstat`, `top` (NC) | – | They read the same `/proc/stat`. |
| Clock offset | **K** `chronyc tracking`. **S** `ntpq`, another NTP server | `chronyc tracking`; `chronyc sources -v` | `tracking` is the same data as ours, with the opposite sign. It is the opinion of chrony about itself. |

### 3.5 Attribution and verdict

| Tool | Can it name the guilty layer? |
|---|---|
| **`tc netem`, link down, stopped process (fault lab)** | **Yes.** You know the cause, the place and the time. The only full reference. |
| You pull a cable, or you switch off the router | **Yes**, for that one fault. Good for 3 to 5 checks by hand. |
| `irtt` from a second computer on a cable to the same target | **In part.** If the cable path is good and the Wi-Fi path is bad in the same second, the fault is not at the provider. |
| `tcpdump` on the measuring host | **In part.** Request sent and no reply: the fault is outside our program. No request: our host is guilty. It cannot separate the driver from the air. |
| Log and counters of the router (OpenWrt) | **In part.** It shows if the line of the router went down at that time. |
| RIPE Atlas | **In part.** Many outside points can show that a provider has a fault. It needs an account and credits. DIAGNOSTICS-METHODS: "not planned", because of privacy. |
| `mtr`, SmokePing, `flent`, speed tests | **No.** They give numbers. A person makes the conclusion. |

Real nights have no label of the true cause. So a high agreement on real nights does not prove a verdict.

## 4. Licence, last release, rights

| Program | Licence | Last release (or activity) | Rights on Linux |
|---|---|---|---|
| tcpdump / libpcap | BSD | 4.99.7, 2026-09-21 / 1.11.1, 2026-11-24 | root or `CAP_NET_RAW` |
| Wireshark, `tshark` | GPL-2.0 | 5.0.1 | none to read a file |
| irtt | GPL-2.0 | 0.9.2, 2026-07-17 | none (own server, UDP 2112) |
| iputils (`ping`, `tracepath`) | BSD-3 / GPL-2.0+ | 20250605 | none, if ping sockets are allowed |
| fping | BSD-like | 5.6, 2026-12-08 | none or `CAP_NET_RAW` (NC) |
| iperf3 | BSD-3 style | 3.22.2, 2026-12-18 | `--bind-dev` may need root |
| iproute2 (`tc`, `ip`, `nstat`) | GPL-2.0 (NC) | commit 2026-12-08 | `tc`: root |
| mtr / SmokePing | GPL-2.0 | 0.97 (date NC) / 2.9.0, 2025-02-19 | NC |
| flent (+ netperf) | GPL-3.0 (MIT) | 2.3.0, 2026-06-16 (netperf: no release; push 2025-07-28) | none |
| crusader | MIT or Apache-2.0 | 0.3.2, 2024-10-03; push 2025-04-29 | none |
| ndt7-client-go | Apache-2.0 | 0.10.1, 2026-01-26 | none |
| BIND `dig` / Knot `kdig` | MPL-2.0 (NC) / GPL (NC) | 9.20.32 / 3.6.3 | none |
| dnsperf | Apache-2.0 | 2.16.0, 2026-08-05 | none. A load tool: do not use it on servers of others. |
| Kismet | GPL-2.0 | 2026-10-R1 | root or suid helper |
| iw / wavemon | ISC (2nd) / GPL-3.0+ | 6.17 in Debian / 0.9.7, 2026-02-08 | reading: none (NC); scan: root (NC) |
| chrony | GPL-2.0 (NC) | 4.9, 2026-08-27 | none for `tracking` (NC) |
| rt-tests (`cyclictest`) / `rtla` | GPL-2.0 / kernel | 2.10 in Debian / with the kernel | NC |
| networkQuality, Wireless Diagnostics | Apple, closed | with macOS | none |

## 5. One session of 60 minutes

**The set and the reason for each**

| Program | Why this one | Its own weakness |
|---|---|---|
| `tcpdump` + `tshark` | Sees the same packets. Covers RTT, loss, DNS, TCP connect and late ticks. | Section 6. |
| `irtt` | Its own packets, its own clock code, loss for each direction. Finds an error that is common to linkwatch and the capture. | Written in Go: its own timer can be late. The server can be guilty. |
| `iperf3` | Speed with a server that you control. | It fills the line. |
| `tc netem` on `SRV` | A known delay and a known loss: the only truth for the size of a number. | Accuracy depends on the kernel timer. Its loss is random; real loss comes in groups. |

`fping` replaces `irtt` if there is no second computer. Then the test has no known cause and no speed part.

**Before the start**

1. Write the pass limits below into the record. Do not change them after the run.
2. `SRV` is a Linux computer on a cable to the same router. Nobody else uses it.
3. In a **separate** test config, set one internet target: `SRV`. Set the speed URL to a file on an HTTP server on `SRV`. For part A and part C, set `speed.enabled = false`.
4. Check the clocks: `chronyc tracking` on both computers. Offset below 10 ms. Repeat it at the end.
5. Close other programs that load the line.

**The parts**

| Part | Time | Runs together | Must not run |
|---|---|---|---|
| A. Quiet line | 30 min | linkwatch, `tcpdump`, `irtt` | `iperf3`, `flent`, `networkQuality`, any speed test, any scan by hand |
| B. Known cause | 15 min | linkwatch, `tcpdump`; `netem` on `SRV`: 5 min `delay 60ms`, 5 min `loss 10%`, 5 min nothing | the same; and stop `irtt` |
| C. Speed | 15 min and more | in turn, never together: linkwatch test, then `iperf3`, 10 pairs (`speed.interval_min = 2`, so 20 min) | `irtt`, and all RTT comparisons |

Commands for part B on `SRV`: `tc qdisc add dev IF root netem delay 60ms`; `tc qdisc change dev IF root netem loss 10%`; `tc qdisc del dev IF root`. **Put `netem` on `SRV`, never on the measuring host** (section 6, point 2). Part C makes the session about 65 minutes. If you have only 60, use 7 pairs.

**Clocks.** `tcpdump` and linkwatch are on one computer and use the same wall clock, so no alignment is necessary. RTT is a difference on one computer: the offset to `SRV` does not matter. For events on two computers, compare to the second, and use the offset from step 4.

**How to compare**

1. Make pairs (section 3.1). Count what has no pair. More than 1 % without a pair: the run is invalid.
2. For each pair: `d = linkwatch - tcpdump`. Draw `d` against the mean of both (Bland-Altman). Give the bias (mean of `d`) and the limits of agreement (bias ± 1.96 s).
3. Do **not** use the correlation as proof. Bland and Altman call it misleading: two tools with a constant error of 20 ms have a correlation of 1.
4. `d` has a long tail (the host is sometimes late), so also give the median and the 2.5 % and 97.5 % points of `d`. If they disagree with the limits, use the points.
5. Loss: make a 2 × 2 table (each tool: answered or lost). Read each pair that disagrees by hand.
6. `irtt` has no pairs. Compare the median of each 5-minute block.

**How many samples.** Part A gives 1800 pairs per target. The standard error of a limit of agreement is about √(3/n)·s: 0.04 s for 1800, but 0.55 s for 10 speed pairs. Neighbouring seconds are similar, so the effective number is lower. If 1800 echoes have no disagreement about loss, the true rate is below 3/1800 = 0.17 %. A disagreement that occurs once in a day is not visible in this session.

**Pass limits, set before the run.** All numbers are proposals (E). The reason is the use of the value in linkwatch, not a measured accuracy.

| Value | Pass | Reason |
|---|---|---|
| RTT, linkwatch − `tcpdump` | 95 % of `d` between −0.1 and +1.0 ms; at most 1 % above 5 ms | The finest rule of linkwatch uses 1.0 ms (second router at home). 5 ms is the planned limit for "host delay". Negative values are impossible, except rounding. |
| `rtt_ms − host_ms`, minus `tcpdump` | median between −0.1 and +0.2 ms | `host_ms` must explain the difference. If not, `host_ms` is wrong. |
| Loss | 0 disagreements without an explanation. Allowed: reply after 900 ms; packet that `tcpdump` dropped | The same packet was answered or not. There is no tolerance. |
| `netem delay 60ms` | median rise of 60 ± 1 ms | A known value. 1 ms is for the timer of the kernel. |
| `netem loss 10%`, 5 min, n = 300 | 6.6 % to 13.4 % | Pure chance: ±1.96·√(0.1·0.9/300). Also: the same lost echoes as in `tcpdump`. |
| Median RTT per 5 min, against `irtt` | within 1 ms | Two quiet blocks of linkwatch differ by up to 0.47 ms ([measurer-quality.md](measurer-quality.md)). Doubled, because the protocol is different. |
| DNS time, TCP connect | the same as RTT | The same clock code. Default intervals: DNS 10 s (180 pairs in 30 min), TCP 5 s (360 pairs). |
| DNS answer code | 0 disagreements with the capture | The same packet. |
| Late ticks | each `overrun` has a gap or a slow reply in the capture, and the reverse | The same event. |
| Speed | bias within ±5 %, limits of agreement within ±15 % | A smaller error changes no conclusion about a line (E). With 10 pairs, only a large error is visible. |
| Wi-Fi fields against `iw` | equal, if both reads are in the same second | Class K: this tests the parser. |

A result outside a limit is a finding, not a failure of the owner's line. First look for the fault in the reference (section 6), then in linkwatch.

## 6. The case against this choice

1. **`tcpdump` is not fully independent.** It runs on the same kernel, with the same driver. Its receive stamp is the same kernel stamp that our `host_ms` uses. It cannot see a delay in the driver, the adapter or the air. The libpcap manual itself says that differences between stamps "will not necessarily accurately reflect" the real differences. A hardware stamp (`tcpdump -j adapter`) or a second computer with a mirror port would be better; Wi-Fi adapters mostly have none (E).
2. **`tcpdump` on the sender does not see the send queue.** The kernel gives it the packet after the queue of the interface (`xmit_one` in `net/core/dev.c`). With `netem` on the measuring host, linkwatch shows +60 ms and `tcpdump` shows 0. Both are right.
3. **`tcpdump` can lose packets**, and then a good reply looks like a loss. RFC 7680 names this error. Read "dropped by kernel" at the end; it must be 0.
4. **`tcpdump` costs CPU** and could make our host late. The filter and `-s 128` keep it small. Run part A once for 5 minutes without it and compare the median.
5. **A home router answers pings with low priority** (the `mtr` manual says this about modern routers). All tools with ICMP see the same wrong delay. They agree, and all are wrong about the traffic of the user. Only `irtt` (UDP through the router) can show it.
6. **`irtt` does not bind to an interface.** I found only `--local=ADDRESS`. With Wi-Fi and cable in the same network, the kernel can use the other interface. Check it in the capture, or switch off the second path.
7. **A test on a good day proves little.** Good agreement at 5 ms does not prove the behaviour at 800 ms. Part B is short. The fault lab must do the rest.

## 7. What stays unverified

- The absolute Wi-Fi signal in dBm. It needs a calibrated instrument. Every program shows what the driver says.
- The busy share of the channel. The number comes from the driver.
- The share of the air and of the driver in one RTT.
- The place of a fault inside the provider's network.
- The true cause of a fault on a real night. Without a label, there is no score.
- Rare errors (less than about once in 600 samples), and errors that appear after days.
- linkwatch on macOS and Windows: it does not run there yet.
- One computer, one adapter, one router: the result is not valid for other drivers.

## 8. Surprising facts

1. A capture on the measuring host is blind to its own send queue (section 6, point 2). Source: [dev.c], V.
2. `ping` does not have a "lost after 900 ms" rule. On Linux, `-W` works only if there is no reply at all; otherwise it waits two RTTs. On macOS, a late reply is counted as received. So its loss is lower than ours for the same line. Source: [ping], macOS manual `ping(8)`, V.
3. macOS `ping` sends in the "control" traffic class by default. On Wi-Fi it can get priority over normal traffic (the effect: E). Source: macOS manual `ping(8)`, V.
4. `cyclictest` keeps the CPU out of deep sleep by default, so it repairs the fault that it should show. Use `--default-system`. Source: [cyclictest], V.
5. In the simulated Wi-Fi of the kernel, the channel is always 12.5 % busy: a fixed number in the source. It can test a parser only. Source: [hwsim], V.
6. `fping` drops replies that are later than its timeout. So `fping -t 900` has the same loss rule as linkwatch, and it is the best simple second opinion for loss. Source: [fping], V.

## 9. Later work and sources

| Proposal | New file or permission |
|---|---|
| **Compare script:** reads a session and the output of `tshark`; prints pairs, bias, limits, the loss table. | One new file in `tools/` or `scripts/`. Tests with synthetic data only. |
| **First session by hand** (section 5), and a short report without addresses. | The owner's yes for: root for `tcpdump` on the Linux computer, `tc` on `SRV`, installation of `irtt`, `iperf3`, `tshark`. |
| **Capture as a witness in the fault lab.** | Belongs to tasks 0740 to 0748. Check first if the witness there already does it. |
| **Store the send time of each echo**, so that pairs are exact. | A change of the session format. Only if the match by time fails for more than 1 %. |
| **Second radio in monitor mode.** | Trial task 0559 is dropped; no open task has it. It needs an adapter. |
| **Decide about jitter:** define it (RFC 3393) or say in the docs that linkwatch has none. | Docs, or a new value. |

**Privacy.** A capture contains addresses and the names that this computer asks for. Keep it on the computer, never in the repository, and delete it after the comparison. A report has only differences and counts.

**Recommendation.** Do the first session by hand, before the fault lab. Reason: it costs one hour and one small script, and it shows if the numbers under each verdict are right. The fault lab then tests the conclusions.

**Sources** (all read 2026-12-23): [tcpdump](https://www.tcpdump.org/manpages/tcpdump.1.html), [releases](https://www.tcpdump.org/), [pcap-tstamp](https://www.tcpdump.org/manpages/pcap-tstamp.7.html), [pcap](https://www.tcpdump.org/manpages/pcap.3pcap.html), [tshark](https://www.wireshark.org/docs/man-pages/tshark.html), fields [icmp](https://www.wireshark.org/docs/dfref/i/icmp.html) [dns](https://www.wireshark.org/docs/dfref/d/dns.html) [tcp](https://www.wireshark.org/docs/dfref/t/tcp.html), [Wireshark releases](https://www.wireshark.org/download.html), [dev.c], [af_packet.c](https://github.com/torvalds/linux/blob/master/net/packet/af_packet.c), [timestamping](https://docs.kernel.org/networking/timestamping.html), [nl80211.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/nl80211.h), [cfg80211](https://docs.kernel.org/driver-api/80211/cfg80211.html), [hwsim], [ping], [iputils](https://github.com/iputils/iputils), [tracepath](https://man7.org/linux/man-pages/man8/tracepath.8.html), [fping], [irtt](https://github.com/heistp/irtt), [irtt client](https://github.com/heistp/irtt/blob/master/doc/irtt-client.md), [irtt server](https://github.com/heistp/irtt/blob/master/doc/irtt-server.md), [mtr](https://github.com/traviscross/mtr), [SmokePing](https://oss.oetiker.ch/smokeping/probe/FPing.en.html), [iperf3](https://software.es.net/iperf/invoking.html), [iperf3 FAQ](https://software.es.net/iperf/faq.html), [flent](https://flent.org/), [crusader](https://github.com/Zoxc/crusader), [ndt7](https://github.com/m-lab/ndt7-client-go), [responsiveness draft](https://datatracker.ietf.org/doc/draft-ietf-ippm-responsiveness/), [dig](https://bind9.readthedocs.io/en/latest/manpages.html), [kdig](https://www.knot-dns.cz/docs/latest/html/man_kdig.html), [dnsperf](https://www.dns-oarc.net/tools/dnsperf), [ethtool](https://man7.org/linux/man-pages/man8/ethtool.8.html), [nstat](https://man7.org/linux/man-pages/man8/nstat.8.html), [ip monitor](https://man7.org/linux/man-pages/man8/ip-monitor.8.html), [netem](https://man7.org/linux/man-pages/man8/tc-netem.8.html), [Kismet](https://www.kismetwireless.net/docs/readme/datasources/wifi-linux/), [wavemon](https://github.com/uoaerg/wavemon), [chronyc](https://chrony-project.org/doc/4.8/chronyc.html), [chrony news](https://chrony-project.org/news.html), [cyclictest], [rtla](https://docs.kernel.org/tools/rtla/rtla-timerlat-top.html), [perf sched](https://man7.org/linux/man-pages/man1/perf-sched.1.html), [RIPE Atlas credits](https://atlas.ripe.net/docs/getting-started/credits.html), [pktmon](https://learn.microsoft.com/en-us/windows-server/networking/technologies/pktmon/pktmon), [Wireless Diagnostics](https://support.apple.com/guide/mac-help/mchlf4de377f/mac), [Bland and Altman 1986](https://www-users.york.ac.uk/~mb55/meas/ba.htm), RFC [2681](https://www.rfc-editor.org/rfc/rfc2681) [3393](https://www.rfc-editor.org/rfc/rfc3393) [7680](https://www.rfc-editor.org/rfc/rfc7680). Manuals on macOS 27.2: `ping(8)`, `networkQuality(8)`.

[dev.c]: https://github.com/torvalds/linux/blob/master/net/core/dev.c
[hwsim]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/virtual/mac80211_hwsim_main.c
[ping]: https://man7.org/linux/man-pages/man8/ping.8.html
[fping]: https://fping.org/fping.8.html
[cyclictest]: https://manpages.debian.org/unstable/rt-tests/cyclictest.8.en.html
