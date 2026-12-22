# Is the measurer itself good? (spec for task 0639)

Status: draft for the owner. Task: [tasks/0639](../../tasks/0639-spec-measurer-quality-and-calibration.md).
Code citations are for master `0cf7f5d5`. Kernel citations `[K..]` are in the section "Sources" (read 2026-12-22, Linux 7.4).
Paths without a prefix are below `crates/`.

## 6. Three sources that the owner accepted (2026-12-22)

The owner accepted: kernel time stamps of our probes, `TCP_INFO` of our own connections, path MTU.
No source needs a new capability, a raw socket, a new address family in the unit, or a packet of another program.
linkwatch already needs Linux 5.7 (`deploy/linkwatch.service:19`, bind to a device without a capability).
Each interface below is older than that.

### 6.1 Which part of a round trip can we know?

Today the RTT is the time in our program: `Instant::now()` before the send and after the receive
(`lw-sense/src/probe/icmp.rs:66`, `:77`). So a slow host makes the network look slow.

| # | Part of the round trip | Who | How we know it | Known after this step? |
|---|---|---|---|---|
| 1 | our send call to the queue of the interface | host | our clock to the stamp `TX_SCHED` | **yes** |
| 2 | queue of the interface (our own upload waits here) | host | `TX_SCHED` to `TX_SOFTWARE` | no: only some drivers give the second stamp |
| 3 | driver, firmware, adapter, on the way out | driver | hardware stamp only | **unknown** |
| 4 | air or cable, access point, router, network, and back | network | rest of the subtraction | only as the sum of parts 2 to 5 |
| 5 | adapter, firmware, driver, on the way in | driver | hardware stamp only | **unknown** |
| 6 | kernel receives the reply to our program reads it | host | stamp `RX_SOFTWARE` to our clock | **yes** |

- A software stamp is not a hardware stamp. The kernel sets `RX_SOFTWARE` just after the driver gives the packet to
  the network stack [K1]. A slow adapter, a firmware queue or Wi-Fi power save in part 3 or 5 still looks like the network.
- So the new value **can clear the network** ("the host was late"). It **can never clear the adapter or the driver**.
- Part 2 is unknown on Wi-Fi. No `skb_tx_timestamp` call is in the transmit files of `mac80211`, `mt76`, `iwlwifi` (mvm),
  `rtw88`, `ath9k`, `ath10k` and `brcmfmac` that we read [K2]. The Ethernet drivers `r8152`, `bcmgenet`, `macb`, `r8169` and
  `e1000e` have it [K3]. Our own load is judged by `self_traffic` as today.
- A hardware stamp needs `CAP_NET_ADMIN` and changes the adapter for all programs (`SIOCSHWTSTAMP`) [K4]. We refuse it.

### 6.2 Source A: kernel time stamps of our echo probes

| Point | Answer |
|---|---|
| Interface | `setsockopt(SO_TIMESTAMPING)` with `TX_SCHED`, `RX_SOFTWARE`, `SOFTWARE`, `OPT_ID`, `OPT_TSONLY`. Reply stamp: control message of `recvmsg`. Send stamp: error queue (`MSG_ERRQUEUE`), as `probe/icmp/errqueue.rs` reads ICMP errors today. |
| Minimum kernel | 4.0 (`OPT_TSONLY`); `TX_SCHED` and `OPT_ID` 3.17; `SO_TIMESTAMPING` 2.6.30 [K5]. Ping sockets give both stamps since 3.0 [K6]. |
| Rust | `nix` 0.32 has `Timestamping`, `ScmTimestampsns` and no name for `TX_SCHED` (`from_bits_retain` takes the bit). No `unsafe`. Not compiled yet. |
| Permission | none. `OPT_TSONLY` also works when `net.core.tstamp_allow_data` is 0 [K7]. |
| Load | 1 `setsockopt` and 1 `recvmsg` more per echo. While one socket asks, the kernel stamps each received packet of the host. On a Raspberry Pi: not measured. |
| Privacy | our own packets only; two durations are stored, no time and no address |
| Stored field | `ProbeResult.host_ms: Option<f64>` = part 1 + part 6, and `MultiResult.host_ms: Option<f64>`. Steps of 0.01 ms. About 16 bytes per result, so about 4 MB per path and day before compression. |
| Value of several targets | `MultiResult.host_ms` = median(RTT) - median(RTT - host part). Absent when one answered probe has no value. |
| Absent value | field not written. It means "not measured", never "0 ms". Report text: "host delay of the probes: not measured". |
| Old reader | ignores the field: these types do not refuse unknown fields. Old session: field absent, result as today. No version step. |
| Kernel or driver gives nothing | no reply stamp, no send stamp, a negative part, or a sum above the RTT (a clock step between stamp and read): the field is absent for that probe. The probe result itself never changes. |
| macOS | `SO_TIMESTAMP_MONOTONIC` exists for the receive side (SDK header). No send stamp was found. `SignalSet.missing.probe_host_delay = not_built`. |
| Windows | `SIO_TIMESTAMPING` is declared (`windows-sys` 0.61); its use for ICMP is not checked. `not_built`. |

Two traps that would make a wrong "0 ms", both seen in the kernel source [K8]:

1. **Do not set `SO_TIMESTAMP` or `SO_TIMESTAMPNS` too.** When the real stamp is missing, the kernel then makes one inside
   `recvmsg`. The host part would be about 0 on a slow host. `SO_TIMESTAMPING` alone gives no stamp in that case, which is right.
2. **Keep one socket with the option open for the whole run.** The kernel turns the stamps on in a later work item after the
   first request, and off after the last one. Our probe opens a new socket for each echo, so a fast router reply could
   arrive before the stamps are on.

**What it proves:** the host was, or was not, late by N ms for this one probe.
**What it does not prove:** where the rest of the delay is; that the adapter is healthy; why a lost probe was lost.

**Which conclusion reads it:**

1. Observer Trust, new reason `t_host_delay`, level `caution`: `host_ms` is 5 ms or more in 1 % of the ticks or more.
   Reason for the limit: `check` already warns when the timer p99 is 5 ms (`lw-check/src/deep.rs`), and 1 % of the ticks is the p99.
2. Attribution, new host suspect `HostDelay`: a tick is explained when its RTT is at or above the degraded limit and
   `RTT - host_ms` is below it. The limits are today's 50 ms (router) and 150 ms (internet) (`lw-model/src/classify_cfg.rs:26`, `:40`).
   It explains one tick each. It never explains a lost probe.
3. The path state and the stored `rtt_ms` do not change. A person can still see both values.

False alarms: **not measured**. No stored session has the field. Step A2 starts only after 7 days of data from the lab host, and
the limit is accepted only with 0 `t_host_delay` on a day with no late tick.

### 6.3 Source B: `TCP_INFO` of our own connections

| Point | Answer |
|---|---|
| Interface | `getsockopt(IPPROTO_TCP, TCP_INFO)` on our own open socket: (1) the TCP probe, after the handshake, before the close; (2) the speed test, after the last byte, before the close |
| Minimum kernel | 2.6.12 or older for the first 104 bytes; 4.6 `tcpi_min_rtt`; 5.4 `tcpi_rcv_ooopack` (232 bytes) [K9] |
| Rust | `sockopt_impl!` with the type `[u8; 232]`, read by offset. **Not `libc::tcp_info`:** its size follows the libc version, and `nix` stops the program (`assert_eq!`) when the kernel returns another length. Read the kernel release once; below 5.4 do not ask. Not compiled yet. |
| Permission | none: the kernel has no check for it [K10] |
| Load | one system call per probe or speed test; no packet |
| Privacy | counters of our own connection. We do not use `sock_diag`: it lists the connections of all programs. |
| Stored field | probe: `Sample.tcp.host_ms` (connect time - `tcpi_rtt`), the same field as in 6.2. Speed test: `SpeedResult.tcp: Option<SpeedTcp>` with `min_rtt_ms: f64`, `rcv_rtt_ms: Option<f64>`, `out_of_order: u32`, `segments_in: u32` (`tcpi_data_segs_in`), `rcv_mss: u32`, `pmtu: u32` |
| Absent value | not written = not read. `rcv_rtt_ms` is absent when the kernel gives 0 (it has no estimate yet). |
| Old reader | ignores the fields; an old session has none and its speed lines do not change |
| Kernel gives nothing | an error or a refused connection (no open socket): absent. The speed result stays valid. |
| macOS | `TCP_CONNECTION_INFO` has `tcpi_srtt`, `tcpi_rxoutoforderbytes`, `tcpi_maxseg` (SDK header). `not_built` now, signal name `tcp_info`. |
| Windows | `SIO_TCP_INFO` is declared; its fields are not checked. `not_built`. |

**What it proves:**

- `tcpi_rtt` after the handshake: the kernel's own time from SYN to SYN-ACK. The rest of the connect time is our program.
- `out_of_order / segments_in`: packets of the download came late or twice, so some were lost or changed places **before this host**.
- `rcv_rtt_ms - min_rtt_ms`: the delay that the download itself made (a queue in the line, the router or the air).

**What it does not prove:**

- Where the loss was. Wi-Fi repeats a lost frame itself, so a bad radio link often shows as delay and not as loss.
- Retransmissions of the download. `tcpi_total_retrans` counts only what **we** sent. In a download the server repeats, and we
  cannot see its counter. So we do not store it: a constant 0 would look like good news.
- Loss of a SYN in the TCP probe. The kernel repeats a SYN after 1 s [K11]; our probe stops after 0.9 s
  (`lw-config/src/config.rs:318`). So a probe that answered had no repeat, with the default profile.

**Which conclusion reads it:** first none, only the speed line of the report: "12 of 48 000 packets came out of order". Then the
findings `median_speed_finding` and `evening_speed_finding` (`lw-core/src/analyze/detect.rs:209`, `:229`) get it as evidence. A limit
for "too many" is not proposed: no session has the value. It needs 20 speed tests or more on 2 hosts. It never changes an attribution.

### 6.4 Source C: path MTU

The probe exists: ICMP echoes of 1500 to 1280 bytes with "do not fragment" (`lw-sense/src/probe/pmtu.rs`). It runs only at the
level `deep` (`lw-run/src/tick/trace_trigger.rs:141`), and no rule reads it. The lab session has 0 `pmtu` events. New: run it at
each level (this replaces decision 1 of [path-trace.md](path-trace.md) §10 for the MTU probe only; the trace stays at `deep`), make its
answer honest, and add one finding.

| Point | Answer |
|---|---|
| Interface | `IP_MTU_DISCOVER = IP_PMTUDISC_PROBE` and `IP_RECVERR` on the ping socket (built) |
| Minimum kernel | 3.0 (ping sockets); `IP_PMTUDISC_PROBE` 2.6.22 [K6] [K12] |
| Permission | none beyond the ping group that each probe needs |
| Load | at most 18 packets per target; gateway and 2 internet targets = 54 packets per path, once after the start and once after a link change, at most once in 300 s. Below 160 kB with the answers. |
| Privacy | the event stores the role of the target, no address |
| Stored field | the event `pmtu` as today, and new `PmtuSize.short_answers: Option<u8>`: answers with fewer bytes than we sent. New trigger `start`. |
| Why `short_answers` | today a cut answer counts as a full one: the read buffer has 256 bytes and only the first 24 bytes are compared (`probe/icmp/errqueue.rs:42`, `:59`). So today the probe proves only the way out, not the way back. |
| Absent value | `short_answers` absent = an older version, the way back is not known. No `pmtu` event = not measured, never "the path MTU is good". |
| Old reader | ignores the field; reads the trigger `start` as `other` (`lw-model/src/model/trace.rs:126`) |
| Kernel or path gives nothing | a socket error keeps its code in `error`. No answer to any size: no result, no finding. |
| macOS | `IP_DONTFRAG` exists (SDK header); no error queue was found in it, so "too big" messages are missing. `not_built`, signal name `path_mtu`. |
| Windows | `IP_MTU_DISCOVER` is declared; not checked for ICMP. `not_built`. |

**Which conclusion reads it:** a new finding `f_pmtu_silent`: "Large packets get lost without a message behind the router. Some
pages or VPN connections can stop." All of these must be true:

1. A size that the host can send got 0 of 3 answers, no "too big" message and no local refusal.
2. A smaller size got 3 of 3 answers in the same probe.
3. The gateway answered the lost size 3 of 3. So the home network carries it.
4. A second internet target shows the same. One server can refuse large echoes; that is not a path fault.
5. The next probe, 300 s later or more, shows the same.

**What it proves:** at that time, echoes of this size did not pass to two servers, and nobody said why.
**What it does not prove:** that TCP suffers (many routers lower the TCP segment size), or who drops the packets.
A smaller MTU **with** a "too big" message is normal (PPPoE has 1492). It gives no finding.
It is never a verdict and never an attribution. False alarms: not measured, 0 events in all three private sessions.

### 6.5 Steps for these sources, in this order

| Step | Content | Files that it owns | The row that fails without it |
|---|---|---|---|
| A1 | time stamps: read and store `host_ms`; the option socket that stays open | new `lw-sense/src/probe/stamp.rs`, `stamp_other.rs`; `probe/icmp.rs`, `probe/icmp6.rs`, `probe/icmp/errqueue.rs`; `lw-model/src/model/probe.rs`, `MultiResult` in `lw-model/src/model.rs`; `multi` in `lw-run/src/tick.rs`; TS bindings | reply stamp 40 ms before the read gives `host_ms` 40; no stamp gives no field; a stamp after the read gives no field |
| B1 | `TCP_INFO` in the probe and the speed test | new `lw-sense/src/probe/tcp_info.rs`, `tcp_info_other.rs`; `probe/tcp.rs`, `probe/tcp6.rs`; `lw-speed/src/lib.rs` (one call); `lw-model/src/model/speed.rs` | 232 bytes with `out_of_order` 7 at offset 224 give 7; 104 bytes give no field and no stop of the program |
| C1 | path MTU at each level, second internet target, `short_answers` | `lw-sense/src/probe/pmtu.rs`, `errqueue.rs` (after A1); `lw-run/src/tick/trace_trigger.rs`, `trace_task.rs`; `lw-model/src/model/trace.rs`; `docs/design/path-trace.md` §4 | an answer of 64 bytes to an echo of 1500 counts as short, not as answered in full; at level `basic` one probe runs after the start |
| A2 | readers of `host_ms`: `t_host_delay`, `HostDelay` | new `lw-core/src/analyze/stages/host_delay.rs`; `stages/observer.rs`, `attribution/candidates.rs`, `attribution/limits.rs`; texts, UI strings | router RTT 60 ms with `host_ms` 45 is explained by the host; with no field it is judged as today |
| C2 | finding `f_pmtu_silent` | new `lw-core/src/analyze/path_mtu.rs`; texts, UI strings | the same rows with one target only, or with a "too big" message, give no finding |
| B2 | speed line and evidence of the speed findings | new `lw-core/src/analyze/speed_tcp.rs`; report texts | a test with 40 of 1000 out of order shows "40 of 1000"; a session with no field shows no such text |

Reason for the order: A1 answers "was it the host?" for each second, and its data must collect before A2 can have a tested limit.
A1, B1 and C1 store data only and change no golden file. A1 and C1 both change `errqueue.rs`, so C1 comes after A1.

## 11. Sources

Files are in <https://github.com/torvalds/linux/blob/master/>; versions were compared by tag.

- [K1] `Documentation/networking/timestamping.rst`, 1.3.1 and 1.3.2.
- [K2] `net/mac80211/tx.c`; below `drivers/net/wireless/`: `mediatek/mt76/{tx,dma,mt792x_dma}.c`, `mediatek/mt76/mt7921/pci_mac.c`,
  `intel/iwlwifi/mvm/tx.c`, `realtek/rtw88/{tx,pci}.c`, `ath/ath9k/xmit.c`, `ath/ath10k/htt_tx.c`,
  `broadcom/brcm80211/brcmfmac/{core,msgbuf,sdio,fwsignal}.c`. The bus layer of `iwlwifi` was not read.
- [K3] below `drivers/net/`: `usb/r8152.c`, `ethernet/broadcom/genet/bcmgenet.c`, `ethernet/cadence/macb_main.c`,
  `ethernet/realtek/r8169_main.c`, `ethernet/intel/e1000e/netdev.c`.
- [K4] `net/core/dev_ioctl.c`, `case SIOCSHWTSTAMP`.
- [K5] `include/uapi/linux/net_tstamp.h` in v3.16, v3.17, v3.19, v4.0; `include/linux/net_tstamp.h` in v2.6.30.
- [K6] `net/ipv4/ping.c` in v3.0 and master (`sock_tx_timestamp`, `sock_recv_timestamp`, `ip_recv_error`).
- [K7] `net/core/skbuff.c`, `skb_may_tx_timestamp`; `Documentation/admin-guide/sysctl/net.rst`, `tstamp_allow_data`.
- [K8] `net/socket.c`, `__sock_recv_timestamp`; `net/core/dev.c`, `net_enable_timestamp` and `netstamp_clear`.
- [K9] `struct tcp_info`: `include/linux/tcp.h` in v2.6.12; `include/uapi/linux/tcp.h` in v4.5, v4.6, v5.3, v5.4.
- [K10] `net/ipv4/tcp.c`, `case TCP_INFO`.
- [K11] `include/net/tcp.h`, `TCP_TIMEOUT_INIT`.
- [K12] `include/linux/in.h` in v2.6.21 and v2.6.22.
