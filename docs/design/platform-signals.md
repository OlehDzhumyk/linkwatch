# Which signals a platform gives (spec for task 0405)

Status: accepted by the owner, 2026-12-22: option a) for D1 to D5. Items 1 (0626), 2 (0627) and 3 (0628) are built. Items 4 to 7 are the open tasks 0629 to 0632. Task: [tasks/0405](../../tasks/0405-platform-capabilities.md).
Owner, 2026-12-22: "first the specification". The state of each signal and the code names are of 2026-12-25, base ec6a67a9 (task 0856).
Dropped task ids in this file: 0407 is now 0678 and 0679; 0408 is now 0680 and 0681.

## 1. Result in short

1. Today a signal that nobody reads is the same as "it did not happen". An adapter reset that macOS does
   not report becomes "network", with the confidence of Linux.
2. Each session on a limited platform stores which signals it has and which are missing, with the reason.
3. A Linux session stores nothing new. No field means "the full Linux set". Golden output does not change.
4. New rule M18: judge the outage as if the missing fault had occurred. If the fault could cover it, the
   result is `inconclusive`. If it could cover 10 % or more (an estimate), the confidence goes one step down.
5. Observer Trust is never `clean` and the canary is never `healthy` while such a signal is missing.
6. In `compare`, a limited point is never proof that "this point stayed up" during its own unclear outage.

### Decisions for the owner

| # | Question | Options (recommended first) | Cost of the recommended option |
|---|---|---|---|
| D1 | What does an old linkwatch do with a Mac or Windows session? | **a) Lines of a limited session have `v` 2, so 1.0.0 and later skip them.** b) `v` stays 1. | Versions 1.0.0 to 1.1.1 show no report data: "Waiting for enough samples to classify path health." The reason is only in the list of monitor gaps. The daily statistics stay readable. 0.13.0 and earlier do not check `v`, so they read the session as Linux with a) and b). With b) all old versions do that. |
| D2 | A short outage that a missing signal could explain | **a) `inconclusive`.** b) `network`, `low`. | Many short outages on a Mac are `inconclusive`. A good second path does not resolve them. A router that answers, the router log, a second path that fails too, or a second point does. |
| D3 | An outage longer than the missing fault can last | **a) One step down (high, medium, low, `inconclusive`) while the fault could be 10 % or more of the outage; then no change.** b) One step down at any length. | The 10 % is an estimate, no data. After 10 minutes these keep the confidence of Linux: Wi-Fi beside a good second path, and Ethernet. A reset that Linux sees gives the same confidence there. A lone Wi-Fi path with a silent router is `inconclusive` at any length with a) and b) (4.3). |
| D4 | How does `LinkState` say "not read"? | **a) `Sample.link` becomes optional.** b) A marker field in `LinkState`. | At most about 50 lines in 21 Rust files and 5 lines in 4 UI files change (tests not counted). The compiler finds each Rust line. Needs D1 a). |
| D5 | Linux with a missing permission (`not_seen permission`) | **a) No change now; a separate task uses M18 for it.** b) Include it here. | On Linux this gap stays open until that task. With b) Linux results change. |

**A cost of the whole design, on each Mac:** no macOS source for `driver_reset` is proved (test MT1 of
[platform-maximum.md](platform-maximum.md)). Until there is one, each Mac session has the canary "unknown" and
Observer Trust `caution` or worse. No Mac session is ever "healthy" or `clean`. Windows is the same until test WT3
proves a source.

## 2. The signals

**How to read the table.** The first word of a platform cell is the state of today:

- `collected`: a session stores it. The cell names the field and its file.
- `planned`: the open task that it names reads it. 0680 and 0681 are blocked: the owner said that Windows waits.
- `missing`: no open task reads it. The cell gives the reason.

`linkwatch run` refuses to start outside Linux (`require_observer` in `crates/lw-run/src/lib.rs`), so no macOS or
Windows cell is `collected`. The text after the state is the source: "yes" means that the platform has a documented
source. It does not mean that somebody ran it. Task 0640 answered each cell that said "not known". Its evidence, links and
the tests with the names `MT` (macOS) and `WT` (Windows) are in [platform-maximum.md](platform-maximum.md).

- `S`: seen in the macOS SDK headers or manual pages of the development Mac.
- `W`: declared in the `windows-sys` 0.52 bindings. A declaration does not prove that a driver fills the value.
- `T7`, `T8`: named by the dropped task 0407 or 0408.
- `R`: a small program ran on the development Mac (macOS 27.2.1, normal user, from a shell, 2026-12-22).
- `D`: documentation of the platform only. Nobody ran it.
- "No source found" means: read as `missing`, reason `platform`.

Paths are below `crates/lw-core/src/analyze/`, unless they start with `crates/`. `facts` is `incident_facts` in
`stages/facts.rs`; `limits.rs` is `attribution/limits.rs`. In the Linux column, `model.rs` is `crates/lw-model/src/model.rs`
and `m/` is `crates/lw-model/src/model/`.

### 2.1 Host signals: they clear or blame the observer

| Signal | Read at | Linux | macOS | Windows | Rule that uses it |
|---|---|---|---|---|---|
| `suspend` | `facts` | collected `SuspendGap` (`m/event_kind.rs`) | planned 0678; yes, with a new clock (R, note 1) | planned 0680; yes, two clocks (D, note 2); WT6 | suspect Suspend, at most 30 s (`limits.rs`) |
| `driver_reset` | `facts` | collected `DriverReset` (`m/host_alert.rs`) | planned 0679 (M8); not proved: IOKit notice (note 3); MT1 | planned 0681 (W9); not proved: device notice (D); WT3 | suspect DriverReset, at most 60 s (`limits.rs`) |
| `throttling` | `facts` | collected `throttled`, `rpi_throttled` (`m/observer_samples.rs`); when temperature or the Pi flags are read | planned 0679 (M5); yes, `thermalState` (R); its meaning for probe delay: MT8 | planned 0681 (W8); yes, `MhzLimit` (D); WT8 | suspect Throttling, 15 s (`limits.rs`); Trust |
| `low_memory` | `facts` | collected `mem_avail_mb` (`m/observer_samples.rs`), `LowMemory` (`m/host_alert.rs`) | planned 0679 (M5); yes, a memory pressure source (registers, R); MT9 | planned 0681 (W8); yes, a low memory notice (D) | suspect LowMemory, 15 s (`limits.rs`) |
| `power_save` | `facts` | collected `power_save` (`m/wifi.rs`), `wifi_power_save` (`m/observer_samples.rs`) | missing; no source found (S) | planned 0681 (W6); notice of a change only (D); first value: WT5 | suspect PowerSave, 2 ticks (`limits.rs`); M4; Trust |
| `scan_external` (a scan of another program) | `stamp` in `crates/lw-run/src/tick/paths.rs` | collected `scan_external` (`model.rs`); when the listener knows the interface | planned 0689 (V77); not proved: event `scan cache updated` starts (R), none seen in 90 s; MT4 | planned 0681 (W6); yes, notice "scan complete" without the program (D); WT4 | suspect Scan, 12 s (`limits.rs`) |
| `clock_jump` | `facts` | collected `ClockJump` (`m/event_kind.rs`) | planned 0678; yes (wall and monotonic clock, S) | planned 0680; yes (same method) | suspect ClockJump, 5 s (`limits.rs`) |
| `clock_sync` | `facts` | collected `clock_synced` (`m/observer_samples.rs`) | planned 0679 (M10); `ntp_adjtime` answers (R, good clock); true on a bad clock: MT3 | missing; no source found; WT7 | M6; Trust `t_ntp`; clock warning of `compare` |
| `traffic` (own load) | `ingest/record.rs` | collected `rx_delta`, `tx_delta` (`model.rs`) | planned 0678 (M1); yes, `if_data64` (S) | planned 0680 (W1); yes, `MIB_IF_ROW2` (W) | suspect SelfTraffic, 30 s (`limits.rs`); Trust |
| `cpu` | `stages/observer.rs` | collected `cpu_pct` (`m/observer_samples.rs`) | planned 0679 (M5); yes, `host_statistics` (S) | planned 0681 (W8); yes, `GetSystemTimes` (W) | finding; Trust `t_cpu` |
| `temperature` | `stages/observer.rs` | collected `temp_c` (`m/observer_samples.rs`) | missing; no source found | missing; no source found | finding |
| `probe_host_delay` | no reader yet | collected `host_ms` (`m/probe.rs`, `model.rs`) | planned 0689 (V81) | missing; no open task | none yet (0644) |
| `tcp_info` | no reader yet | collected `SpeedResult.tcp` (`m/speed.rs`), `host_ms` of the TCP probe (`m/probe.rs`) | planned 0679 (M9) | planned 0680 (W4) | none yet (0644, 0646) |

Our own scan, our own speed test and late ticks come from linkwatch itself. They are not platform signals.
`HostSample.throttled` is a plain `bool`: it cannot say "not read". No type change is necessary, because on a
limited platform the set says it. The writer lists `throttling` as given only if a source was read.

1. macOS `CLOCK_MONOTONIC` continues while the system is asleep (`clock_gettime(3)`). linkwatch takes
   `boot - monotonic` as the sleep time (`crates/lw-run/src/tick/timing.rs`), and `boot_ns` is `mono_ns`
   outside Linux (`boot_ns` in `crates/lw-clock/src/lib.rs`). So the present code never sees a sleep on a Mac.
   `CLOCK_UPTIME_RAW` stops in sleep. Until task 0678 uses it, `suspend` is missing on macOS.
2. `boot_ns` is `mono_ns` there too. Task 0680 must give a real boot clock first (`platform-seam.md` §9):
   `QueryInterruptTime` counts sleep, `QueryUnbiasedInterruptTime` does not.
3. A changed interface index shows that an adapter went away. A reset that keeps the index does not show.
   IOKit has a "service terminated" notice. A program can register for it (R). Test MT1 must show
   whether a Wi-Fi reset sends it.

### 2.2 Path and Wi-Fi signals: they show where the network failed

| Signal | Read at | Linux | macOS | Windows | Rule that uses it |
|---|---|---|---|---|---|
| `link` (present, up, carrier, address, gateway) | `crates/lw-core/src/classify.rs` | collected `link` (`model.rs`) | planned 0678 (M1); yes (T7) | planned 0680 (W1); yes (T8) | path state; "no link" coverage |
| `link_events` (carrier loss) | `facts` | collected `LinkDown` (`m/rtnl_event.rs`), `LinkChange` (`m/event_kind.rs`) | planned 0678 (M1); yes, kernel event socket opens (R); no event seen: MT1 | planned 0680 (W1); yes, `NotifyIpInterfaceChange` (D); WT9 | cause "cable side" |
| `wifi_signal` | `facts` | collected `signal_dbm` (`m/wifi.rs`) | planned 0679 (M4); yes (R) | planned 0681 (W2); yes, without location permission (D); WT1 | M3; headline `wifi_weak` |
| `wifi_channel` | `facts` | collected `channel`, `freq_mhz` (`m/wifi.rs`), `ChannelChange` (`m/event_kind.rs`) | planned 0679 (M4); yes (R) | planned 0681 (W2); yes, without location permission (D); unit: WT1 | causes "channel switch" and "roam"; bands in `compare` |
| `wifi_id` (SSID, BSSID) | `crates/lw-core/src/compare.rs` | collected `ssid`, `bssid` (`m/wifi.rs`) | missing: no location permission (D1 of platform-maximum); yes, with location permission (S, T7) | missing: no location (D4 of platform-maximum); yes, with location permission on Windows 11 (T8) | network match of `compare`; roam |
| `wifi_busy` | `facts` | collected `busy_ms` (`m/wifi.rs`); when the driver gives it | missing; no source found (S) | missing; no source found | M1 |
| `wifi_retries` | `iface_wifi_findings` in `detect.rs` | collected `tx_retries` (`m/wifi.rs`); when the driver gives it | missing; no source found (S) | planned 0681 (W7); declared (D: `ullRetryCount`); driver support: WT2 (note 4) | finding `f_retries`; pack; no attribution rule |
| `wifi_beacon_loss` | `iface_wifi_findings` in `detect.rs` | collected `beacon_loss` (`m/wifi.rs`); when the driver gives it | missing; no source found (S) | missing; no source found | finding; task 0600 |
| `wifi_disconnect` (who ended it) | `facts` | collected `WifiDisconnect` (`m/event_kind.rs`) | missing; link change only, no reason (S) | missing: the reason needs a capability; time yes; the reason only with a capability (D) | cause "AP side"; it excludes scan, power save and own traffic |
| `gateway_mac` | `match_networks` in `crates/lw-core/src/compare.rs` | collected `gateway_mac` (`m/target.rs`) | missing; **no**, reason `permission`: macOS 27 gives a placeholder (R, note 5) | planned 0681 (W10); yes, `GetIpNetTable2` (W) | network match of `compare`: equal means `same` |
| `lease` | `crates/lw-core/src/classify/dns.rs` | collected `LeaseInfo` (`m/lease.rs`) | planned 0679 (M6); yes, `SCDynamicStoreCopyDHCPInfo` (R) | planned 0681 (W10); yes, `LeaseObtained` (W) | DNS class; evidence "DHCP change" |
| `resolvers` | `dns_cause` in `attribution/network.rs` | collected `dns` (`m/lease.rs`), `dns_class` (`model.rs`) | planned 0679 (M6); yes, `kSCPropNetDNSServerAddresses` (R) | planned 0681 (W10); yes, `FirstDnsServerAddress` (W) | DNS class and cause |
| `isp_hop` | `crates/lw-core/src/classify.rs` | collected `isp` (`model.rs`) | planned 0678 (M2); yes, ICMP socket with a TTL (R) | planned 0680 (W3); yes, `IcmpSendEcho2Ex` with a TTL (D) | line against internet; M16; network match |

A missing `lease`, `resolvers` or `isp_hop` gives a result that exists today: no DNS class, or M16. None of them can
clear the observer, so M18 does not use them.

The router log and the router API are network sources. The configuration decides them, not the platform.

4. Task 0405 says that Windows gives no retries. The Windows declarations have a retry counter. Task 0681
   must try it on a real adapter. Until then the signal is missing there. The counter is the number of frames that
   needed a repeat. The Linux counter is the number of repeats. `compare` must not compare them.
5. The routing table gives no router MAC to a normal program. A route question gives the constant `02:00:00:00:00:00`.
   Rule 8 of section 6 would then say `same` for two different homes. The reader must store "missing", never this value.

### 2.3 Later readers

Task 0600 adds its own evidence text for `scan_external`. It also adds readers for a soft driver reset,
`power_source`, `vpn_route`, station rate, disconnect reason and public address. Each new reader adds three
things in the same branch: a signal name, a row in this table, and a line in the M18 table (section 4). A session
on Linux stores each of these values now; 0600 is only the analysis:

| New signal | Linux | macOS | Windows |
|---|---|---|---|
| `power_source` | collected `on_battery` (`m/observer_samples.rs`) | planned 0679 (M5); yes (R) | planned 0681 (W8); yes, `GetSystemPowerStatus` (D) |
| `vpn_route` | collected `vpn_default_route`, `tunnel_up` (`m/observer_samples.rs`) | planned 0679 (M6); yes, primary interface and routes (R); no VPN was active | planned 0681 (W10); yes, `GetBestRoute2` (D) |
| station rate | collected `tx_bitrate_mbps`, `rx_bitrate_mbps` (`m/wifi.rs`) | planned 0679 (M4); transmit rate only (R) | planned 0681 (W2); both directions (D); unit: WT1 |
| disconnect reason | collected `WifiDisconnect` (`m/event_kind.rs`) | missing; no source found | missing; only with a capability (D) |
| soft driver reset | collected `DriverResetSoft` (`m/host_alert.rs`) | planned 0679 (M8); not proved; MT1 | planned 0681 (W9); not proved; WT3 |
| public address | collected `PublicAddrEvent` (`crates/lw-model/src/public_addr.rs`) | planned 0689 (V81); same method as Linux, no platform source | missing: no open task; same method as Linux, no platform source |

## 3. The stored field

### 3.1 Shape

`SessionMeta.signals: Option<SignalSet>`, not written when `None`. Example in `meta.json`:

```json
"signals": {
  "platform": "macos",
  "given": ["link", "link_events", "traffic", "clock_jump", "cpu", "wifi_signal", "wifi_channel"],
  "missing": {
    "driver_reset": "platform", "power_save": "platform", "suspend": "not_built",
    "scan_external": "not_built", "wifi_busy": "platform",
    "wifi_retries": "platform", "wifi_id": "permission"
  }
}
```

- `platform`: `linux`, `macos`, `windows`; another value reads as `other`.
- `missing` gives the reason. `platform`: the OS has no source. `not_built`: this version does not read it.
  `permission`: the OS refused. `no_device`: the host has no such part. Another value reads as `other`.
- **A signal in both lists is missing, with the stored reason (ADR 0024).**
- **A signal in neither list is missing, with the reason `other`.** A later analyzer can read a signal that an
  old Mac session did not know. A list of only the missing names would show that signal as given.
- An unknown name in a list is ignored.

### 3.2 The event for changes

`meta.json` is written once, and a continued session keeps it. One session can hold runs of several versions.
So the same set is also an event, `EventKind::Signals(SignalSet)`:

1. After `start`, in each run on a limited platform.
2. At each change: a permission is given or taken away, or a source starts or stops.
3. After `start` of a Linux run, only when the session already holds a limited set. The event has the full set.

The analyzer uses the newest event at or before a time. With no such event it uses the meta field. A signal
is given for an outage only if it was given for the whole near window, from 30 s before the start to 15 s
after the end (`HOST_NEAR_BEFORE_S` and `HOST_NEAR_AFTER_S`).

Three existing places need the event:

- `keeps_event` (`ingest.rs`), or the stages never see it.
- `crates/lw-session/src/kept.rs`: the set that was true at the cut stays when old days are deleted.
- The allow-list of the evidence bundles (`crates/lw-store/src/evidence/redact.rs`). The set has no private data.

### 3.3 Who writes it, and how old and new meet

| Case | Result |
|---|---|
| Writer | `open_store` (`crates/lw-run/src/session_run.rs`) from one function of `lw-sense` for each OS |
| Linux, new version | writes no field and no event (one exception: 3.2, item 3) |
| Old session, new reader | no field and no event: the full Linux set, the same result as today |
| Limited session, old reader, D1 a) | each line has `v` 2: skipped, and the report says "a newer linkwatch reads them" (`crates/lw-session/src/acc.rs`) |
| Limited session, old reader, D1 b) | the field and the event are ignored: a Mac outage reads as on Linux, with a wrong confidence |

The rule is "`v` 2 when the set of the run has a missing signal". Linux continues to write 1, so an old reader
still reads Linux sessions of a new version. The old reader does not check `v` in `meta.json`; it lists the
session, as `docs/CONTRACTS.md` requires.

**`readable(2)` comes in the last build item.** A version that reads `v` 2 without M18 would blame the network
with the confidence of Linux. Until item 7, each version skips such lines as newer, also a line with `link: null`
(`readable` in `crates/lw-model/src/stored_line.rs`). So items 1 to 6 can be in different releases.

## 4. The masking rule M18

### 4.1 What exists, and what is new

- **Used again:** `apply_masking`, `Blind`, `Inconclusive`, the suspects with their time limits, `SessionBlind`.
- **`not_seen` is not sufficient.** It has two forms. The analyzer reads neither.
  - An event says that one stream is closed (kernel log, manager, lease, uevent, rtnetlink). Its `why` maps to
    the reason: `permission` to `permission`, `not_linux` to `platform`.
  - `RunCounters.not_seen` names polled values, such as `rfkill`, `vpn_active`, `power_supply` and the interface
    counters (`crates/lw-sense/src/run_counters.rs`, `sentinels.rs`). It is a list of names with no
    reason. It has no entry for power save, throttling or an adapter reset.
  - Both list only what is missing. A signal that an old version did not know is in neither, and would read as
    given.
- **New:** `BlindCause::SignalMissing` for 4.2 and 4.3, and the test "could the missing fault explain this outage?".

### 4.2 The test for one incident

M18 looks at an incident whose attribution blames the network (`Attribution::is_network_caused`). It takes
each missing host signal of section 2.1 that has a suspect. It makes the suspect as if the signal had fired,
with the present time limit, and grades it with the present code (`attribution/grade.rs`).

1. **Excluded: no change.** One of these is true:
   - The router or the internet answered in the bad ticks (`proves_beyond_router`,
     `crates/lw-core/src/classify/evidence.rs`). Then the adapter and the host worked. This does not
     exclude own traffic, because own traffic can fill the line.
   - The existing test `contradicts` (`attribution/network.rs`) says so. Examples: the router log shows the
     fault; another path failed too, for a fault of one adapter.
   - For `scan_external` only: the path had no link in the outage. Then the scan is the reconnect, a result of
     the outage. Linux has the same rule (`stamp` in `crates/lw-run/src/tick/paths.rs`).
2. **The fault could cover the outage** (`covers` in `grade.rs`): `inconclusive`, confidence `low` (D2).
3. **The fault could be 10 % or more of the outage** (`MIXED_RATIO`): the confidence goes one step down. Below
   `low` comes `inconclusive` (D3).
4. **Less than 10 %:** no change of the result. A fault that Linux sees gives the same answer there. The
   incident still names the missing signal.

With several missing signals, the strictest result wins, and one line names all of them.

| Missing | Path | `inconclusive` up to | One step down up to | Excluded by |
|---|---|---|---|---|
| `driver_reset` | each path | 60 s | 600 s | router answered; other path failed; router log; cable side |
| `suspend` | each path | 30 s | 300 s | router answered; router log |
| `traffic` | each path | 37.5 s | 300 s | another path without own traffic failed too; AP side; router log; cable side |
| `throttling`, `low_memory` | each path | 18.75 s | 150 s | router answered; other path failed; router log; cable side |
| `scan_external` | Wi-Fi only | 15 s | 120 s | router answered; other path failed; AP side; router log; no link |
| `clock_jump` | each path | 6.25 s | 50 s | router answered; router log |
| `power_save` | Wi-Fi only | 2 ticks | none | router answered; other path failed; AP side; router log |

"Cable side" is evidence on an Ethernet path only.

The limits come from `attribution/limits.rs`: a suspend and a reset must cover all of the outage, the others
80 % of it (`OBSERVER_RATIO`). The 10 % (`MIXED_RATIO`) and the 80 % are engineering estimates, no data.

**A second path that stayed good does not cancel M18 for an adapter fault.** A good Ethernet path does not
show that the Wi-Fi adapter was well. So M18 must not use the `independent` test of M1 and M3
(`attribution/blinding.rs`).

### 4.3 The other missing signals

| Missing | Result |
|---|---|
| `wifi_busy`, `wifi_signal` | **`inconclusive`, `low`, at any length**, with a blind for Router and Line, as M1 and M3 do for a busy or weak radio. The conditions are those of M1: a Wi-Fi path, no independent evidence (`blinding.rs`), and not proved beyond the router. Here a good second path does count as independent. |
| `wifi_disconnect`, `link_events` | Less evidence, so the confidence is lower with no new rule. |
| `wifi_retries`, `wifi_beacon_loss` | The finding is absent. The report says "not read", not "0". No attribution rule reads them. |
| `clock_sync` | Unknown, as today (`None`). Not synchronized is not assumed. |
| `suspend` | M9 has no `SuspendGap` event, so it does not name the sleep time, and no outage is marked as cut by it. The session line says that sleep time is not known (element Timing). |
| `power_save` | M4 gives no blind. The session line says that RTT, stall counts and bufferbloat can come from power save (element Latency). |
| `traffic` | M13 gives no blind for own evening traffic. The session line says that an evening pattern cannot be blamed on the provider (element Isp). |

macOS has no source for `wifi_busy`. So on a Mac a lone Wi-Fi outage with a silent router is always `inconclusive`.

The task row "without Wi-Fi retry data the finding is inconclusive" is not true as a rule about retries: no
attribution rule reads them, and many Linux drivers do not give them. A Linux result would change. The signal
that clears the Wi-Fi adapter is `driver_reset`. A session without it passes the row through 4.2.

### 4.4 The rest of the result

- **Origin:** an incident that M18 makes `inconclusive` has the origin `unknown`. Today `origin_of`
  (`stages/facts.rs`) gives `network` to each `inconclusive` incident, and also when host samples exist.
- **Availability:** the time stays bad, because the path did fail. A note says that some of it can be the host.
- **Observer Trust:** at least `caution`, with the new reason `t_signals_missing`. No new trust level. Each missing
  signal of 2.1 forces it, except `temperature`, which gives no Trust reason today. `power_save` and
  `scan_external` force it only if the session has a Wi-Fi path. A missing signal of 2.2 does not: it says
  nothing about the host.
- **Session lines:** one `SessionBlind` for each blinded element: Network (M18), and Timing, Latency and Isp from
  4.3. Each names its missing signals, and Wi-Fi signals only if the session has a Wi-Fi path.
- **Hint:** M18 needs its own text for "what would change the result". The text of M1 offers a second path, but a
  good second path does not cancel M18.

### 4.5 Case table

The Mac has `suspend`, `clock_jump` and `traffic`. It has no `driver_reset`, `power_save`, `scan_external`,
`throttling`, `low_memory` and `wifi_busy`, unless the row says so. The results follow from the code and the rules
above; nobody ran them. "Lone" means that no other path took part.

| # | Case | Linux | Mac | Rule on the Mac |
|---|---|---|---|---|
| 1 | Adapter reset, 20 s, lone Wi-Fi | observer, medium | inconclusive | `driver_reset`, up to 60 s |
| 2 | Adapter reset, 20 s, Ethernet good | observer, high | inconclusive | as 1: a good second path does not cancel it |
| 3 | Router fault, 20 s, lone Wi-Fi, router silent | network, low | inconclusive | as 1, and `wifi_busy` |
| 4 | Router fault, 2 min, lone Wi-Fi | network, low | inconclusive | `wifi_busy`, at any length |
| 5 | Router fault, 2 min, lone Ethernet | network, low | inconclusive | 60 of 120 s is 50 %: one step below `low` |
| 6 | Router fault, 2 min, Wi-Fi and Ethernet fail | network, high | network, high | the other path excludes each adapter fault |
| 7 | As 6, and `suspend` is missing | network, high | network, medium | 30 of 120 s is 25 %: one step down |
| 8 | Wi-Fi fault, 2 min, Ethernet good | network, medium | network, low | 50 %: one step down |
| 9 | Wi-Fi fault, 11 min, Ethernet good | network, medium | network, medium | 60 of 660 s is 9.1 %: no change; the signal is named |
| 10 | Router fault, 11 min, lone Wi-Fi | network, low | inconclusive | `wifi_busy`, at any length |
| 11 | Router fault, 11 min, lone Ethernet | network, low | network, low | 9.1 %: no change; the signal is named |
| 12 | Busy channel (70 % or more), 11 min, lone Wi-Fi | inconclusive (M1) | inconclusive | `wifi_busy`, at any length |
| 13 | Wi-Fi and Ethernet fail together, 20 s | network, high | network, high | as 6 |
| 14 | As 13, and `suspend` is missing | network, high | inconclusive | up to 30 s: a sleeping host loses both |
| 15 | As 13, the Ethernet link is unread and its probes fail | network, high | inconclusive | Ethernet is no witness (5.1), then as 3 |
| 16 | Scan of another program, 12 s, Ethernet good; `driver_reset` is given | observer, high | inconclusive | `scan_external`, up to 15 s |
| 17 | Internet fault, 20 s, router answers, lone Wi-Fi | network, low | network, low | the answers exclude each host fault |
| 18 | Adapter hangs, 15 min, Ethernet good | network despite host, medium (reset seen) | network, medium | 6.7 %: a limit of Linux and Mac |

Rows 9, 11 and 18 have the confidence of Linux (D3). With D3 b) they become `low`, `inconclusive` and `low`. Row 18
is an observer fault that both platforms blame on the network, because it lasts longer than its limit.

## 5. Types that cannot say "not read"

### 5.1 `LinkState` (`crates/lw-model/src/model.rs`)

Outside Linux a read gives the default value, which means "the interface is absent". On Wi-Fi this is an
outage. On another role it is "no link", which hides an outage.

| Option | Stored format | Old reader | Risk |
|---|---|---|---|
| **a) `Sample.link: Option<LinkState>`** (recommended with D1 a) | `null` when not read; Linux lines do not change | skips the line as newer | none hidden: the compiler shows each reader |
| b) marker `unread: true` in `LinkState` | new field, only when true | reads "absent": a false outage | a reader that forgets the marker makes a false outage |
| c) `Option<bool>` for each field | `null` in fields | cannot read the line | many states without a meaning |

With D1 b) only option b) is possible, because an old reader needs the field.

One failed part (interface, address or route) makes the whole link "not read". The rules for such a tick:

1. An internet probe answered: the normal state from the probes.
2. The internet probes failed: `Unknown`. It is not an outage and not good. It counts as `no_result` in the
   coverage, also while the classifier holds the state before it (`UNKNOWN_HOLD_TCP_PERIODS`,
   `crates/lw-core/src/classify/limits.rs`).
3. The existing hold keeps an open outage open for a short run of such ticks. After the hold the state is
   `Unknown`, and the time is `no_result`, not a recovery.
4. **Such a tick makes the path no witness.** The path is not comparable for an outage in which it has a tick of
   rule 2. Today `record_coverage` (`ingest/record.rs`) adds `NoResult` ticks to the coverage, so
   `comparable_paths` (`stages/cross_path.rs`) takes the path as `Ok`. The result is then "Wi-Fi fault, medium"
   when both paths failed.
5. **On each platform, a path with only `NoResult` ticks in the outage is not comparable.** The coverage line keeps
   its spans; the witness test needs its own data. This can change a Linux result, but only if such ticks exist.
   The golden sessions have none (task 0628: 0 of 13 576 samples).
6. **No `LinkChange` event goes to or from an unread link.** `LinkTrack::read`
   (`crates/lw-run/src/tick/links.rs`) compares with the last link that was read. If not, a good link and then
   an unread one is a false carrier loss: cause "cable side", `network`, high, and no host suspect.

Item 3 (0628) builds the rules. `classify/link_facts.rs` names a tick of rule 2 a blind tick; `analyze/witness.rs`
holds rules 4 and 5. An `Unknown` tick is not in the hour rows (`not-measured-time.md` §2, item 3). A platform
that can never read `link` cannot measure the path: `run` has no path there, also with a role in the
configuration (`READS_LINKS` in `crates/lw-sense/src/link/`).

The live verdict and the report apply rule 4 to different times. The live verdict knows only the tick: a blind
path is no witness in that tick. The report knows the outage: one blind tick in it is enough.

### 5.2 The other types

The column "Today" is the state before item 2. Item 2 (0627) built the rows `IfaceRole`, the lists and
`IfindexWatch`, and `Traffic` in memory. Item 3 (0628) built the stored `rx_delta` and `tx_delta`.

| Type | Today | Recommended | Stored format |
|---|---|---|---|
| `Link6` (`model/ipv6_fields.rs`) | empty value | No type change. No verdict reads it. A signal name `ipv6` in the set says it. | none |
| `IfaceRole` (`model.rs`) | an unread role is `Other` | `detect_role` returns `Option`. A path with no role is not measured, and a note names it. The configuration can give the role. | none. A new stored value `unknown` makes an old reader drop the line. |
| `Traffic` (`crates/lw-sense/src/counters.rs`) | a failed read is 0 bytes | `Option<u64>` in memory and in `rx_delta`, `tx_delta`. Linux continues to write a number. | `null` only in a line with `v` 2. With D1 b): a marker. |
| Readers that return a list (`net_names`, `physical_names` in `crates/lw-sense/src/link/sys_other.rs`) | "not read" is an empty list | `Option` or `Result` in memory | none |
| `IfindexWatch` (`crates/lw-sense/src/link.rs`) | It has a value for "unreadable", `Some(0)`. But the non-Linux reader `ifindex_sysfs` (`link/sys_other.rs`) gives `None`, which means "gone": a false adapter reset after a known index | The non-Linux reader gives "unreadable", with a named value and not 0 | none |

## 6. `compare`

Today only network-caused episodes make a cluster (`clusters` in `crates/lw-core/src/compare/cluster.rs`). A session is
"unaffected" only if it stayed up in that time (`stayed_up`, task 0613, built after this text). With M18 alone, a
shared outage of Linux and Mac would lose the evidence of the Mac. So these rules must be
ready before the writer (item 7). File names in this section are in `crates/lw-core/src/compare/`. Here an "M18
incident" is one that a missing signal made `inconclusive`, by 4.2 or by 4.3.

1. A limited point with an M18 incident at the time of a cluster is never "unaffected". It is also no good path
   for `one_path::reconcile` (`one_path.rs`).
2. The limited point joins the cluster if both are true. The failure of the other host is then independent evidence.
   - The network match is `same` or `likely`.
   - Its M18 incidents cover at least half of the time of the cluster. This is the share that two paths of one host
     need today (`CROSS_PATH_OVERLAP_SHARE`, 0.5, an engineering estimate).
3. If one of them is false, the limited point takes no part in that cluster. Example: Linux fails for 2 h, and a Mac
   adapter resets for 20 s in that time. Without the share the result is a false `shared`.
4. An M18 incident cannot start a cluster. Only limited points failed together: `not_confirmed`, with its own text.
   Two hosts can sleep at one time.
5. A limited point that did not fail stays a good witness, because its probes answered. A point is no witness
   if each of its paths is no witness in the cluster (5.1, rules 4 and 5): it takes no part. The present `stayed_up`
   (`stayed_up.rs`) looks at the time of the cluster and does not count time that nobody measured.
6. A point with M18 incidents shows its numbers, but it is not ranked best or worst
   (`best_worst.rs`). Linux takes observer outages out of availability; a limited point cannot.
7. One finding for each limited point names its missing signals. A missing `clock_sync` gives a clock
   warning; today `None` gives none (`warn_clocks` in `crates/lw-core/src/compare.rs`).
8. The network match does not change. Equal gateway MACs give `same`, also without `wifi_id`. Without
   `gateway_mac` and `wifi_id` the result is at most `likely` (gateway IP and subnet).

The report of the Mac session does not change. Only the comparison uses the second point.

Linux had the same "unaffected" defect for each episode that is not network-caused: M1, M3, and an observer
episode on a point that is not polluted. Task 0613 corrected it.

## 7. Surfaces

| Surface | Change |
|---|---|
| Headline | No new verdict. The sentence "n incident(s) could not be attributed" exists (`crates/lw-core/src/verdict/mod.rs`), but only with no network incident. |
| Markdown | Trust reason, session limit line, and the blind in the outage table. "Not read" for missing Wi-Fi counters. |
| Support pack | Warning `signals_missing`; readiness at most `medium`. "Observer excluded: 0" and "power save off" are not listed as facts when the signal is missing (`crates/lw-core/src/pack_rules/ruled_out.rs`). |
| Web UI | Texts for the new blind, reason and signal names in `locale_en.ts` and `locale_uk.ts`; `report.ts` shows session blinds already. Bindings and `dist`. |
| Advisor | A row in `removed_by` and `BLINDS` (`crates/lw-core/src/advisor/escalate.rs`). Advice: the router log or a second point. A good second path does not remove this blind. No advice about a setting that was not read. |
| Alerts, Now view | The canary mark is `Unknown`, never `Healthy`, when a signal with a host alert is missing (`driver_reset`, `throttling`, `low_memory`). On a Mac this is each session today. The text "Canary health unknown." exists (`crates/lw-core/src/verdict/alert_text.rs`). |
| Daily summary | Trust and blinds are stored by name, so no format change. |
| Evidence bundle | The `signals` event. An unknown canary keeps the bundle first, as for network outages (`network_caused` in `crates/lw-core/src/verdict/canary_health.rs`). |
| Web API, guest view | The guest view lists each meta field (`strip_meta` in `crates/lw-web/src/api/guest_view/meta.rs`): show the set. |

Entry points: `run` writes the set. CLI reports and the web API read it through the one session loader. The live
monitor uses it for the canary mark only; live has no confidence value.

## 8. Build items

**New order (owner, 2026-12-23):** item 7 (0632) comes before items 4 to 6, with a strict guard: a session with a missing signal blames nobody.
Task 0754 removes the guard after items 4 to 6. Where the text below says "last", this line wins.

Each item is one branch and passes CI alone. No platform writes the set before item 7, so items 1 to 6 change no
real session. Synthetic sessions test them.

State on 2026-12-25: items 1 to 3 are built (0626, 0627, 0628). Items 4 to 7 are open (0629, 0630, 0631, 0632).

| # | Item | The row that fails without it |
|---|---|---|
| 1 | Model: `SignalSet`, meta field, event, bindings. The two exhaustive matches of `crates/lw-web/src/api/guest_view.rs` and `guest_view/events.rs`, and the rule in `redact.rs`. `docs/CONTRACTS.md`, a new ADR (next free number). No `readable(2)`. | A signal in neither list reads as missing. A meta without the field reads as the full set. |
| 2 | `lw-sense`, memory only: `Option` for the role and the lists; "unreadable" from the non-Linux index reader. | The watch knows an index and then gets the value of the non-Linux reader: no adapter reset. |
| 3 | `Sample.link` and the traffic deltas are optional. The rules of 5.1 in the classifier, the coverage, the witness test and `LinkTrack::read`. The 5 UI lines (`cards.ts`, `first_run.ts`, `topology.ts`, `wifi.ts`). | Unread link and failed probes: no outage, and not good time. Unread link and good probes: `ok`. Case 15: Ethernet is no witness, also in the hold. Good link, then unread: no `LinkChange`. |
| 4 | Analyzer: the set over time, M18, 4.3, origin, Trust, session lines, `kept.rs`. All code that must know the new `BlindCause`: `removed_by` and `BLINDS` (`advisor/escalate.rs`), `blind_words` (`crates/lw-check/src/readiness/escalate.rs`), `BLIND` (`escalate.ts`), and the texts in both languages, bindings and `dist`. `INCIDENT-ATTRIBUTION.md` §10, `ANALYSIS-MAP.md`. | Each row of 4.5 except 15. A Linux session with no field: the same result. A permission lost at 12:00: an outage at 11:00 is judged as before. |
| 5 | `compare`: rules 1 to 8 of section 6. | Linux and Mac fail together: `shared`, not `local`. Linux 2 h and Mac 20 s: not `shared`. |
| 6 | The other surfaces of section 7: canary, alerts, pack, Markdown, guest view. | Missing `driver_reset`: the canary is `Unknown`, and the pack does not say "observer excluded". |
| 7 | Last: `readable(2)` and the writer. A set for each OS in `lw-sense`; `lw-run` writes the field, the event and `v`. A frozen compat file with `v` 2. | A `v` 2 line loads. A run with a limited set writes `signals` after `start` and `v` 2. A Linux run in a Linux session writes neither. |

Items 1 to 6 can be in different releases: no version writes or reads `v` 2 before item 7. Item 7 needs all of them.
Task 0678 (macOS) and task 0680 (Windows) come after item 7. They remove the refusal of `run` (`require_observer` in `crates/lw-run/src/lib.rs`) for their OS.

Golden files: no item changes one. Items 3 and 4 also need the local-Docker check with the local fixtures.

## 9. Invariants

| Question | Answer |
|---|---|
| Does a Linux session give the same golden output? | Yes by design: no field, no event, `v` 1, and M18 needs a missing signal. One rule is for each platform (5.1, rule 5); it needs `NoResult` ticks. Items 3 and 4 must prove it. |
| Can an old session be read? | Yes. No field means the full Linux set. `v` 1 stays readable. |
| Can a missing signal read as good? | In a limited session, no. Neither list means missing. Trust is not `clean`, and the canary is not `healthy`. A missing radio signal is `inconclusive` as a bad radio (4.3). An unread path is no witness (5.1). Exception: a version before 1.0.0 reads the session as Linux (D1). |
| Can an observer fault be blamed on the network because a signal is missing? | Yes, in one case that Linux shares: the fault lasts so long that its limit is less than 10 % of the outage (case 18). Below that: `inconclusive` or a lower confidence, unless evidence excludes the fault. On Linux with a missing permission: yes, as today, until the task of D5. |

## 10. Hard cases

| Case | Behaviour |
|---|---|
| The platform gives the signal, the permission is missing | Limited platform: `missing` with `permission`, and M18 uses it as any missing signal. Linux: the `not_seen` event as today (D5). |
| A signal starts in the middle of a session | An event at that time. An outage before it, or with a near window across it, is judged without the signal. |
| A session moves between versions | On a limited platform each run writes its own set after `start`. A session of Linux runs only has none: the full Linux set. |
| A session folder moves from Linux to a Mac and continues | The first Mac run writes its event. The time before it keeps the Linux rule. |
| The folder moves back to Linux | The Linux run writes the full set as an event (3.2, item 3). An old Linux version does not, so its time keeps the limited set: less confidence, no wrong blame. |
| A Linux host without Wi-Fi | No field and no change. |
| A Mac without Wi-Fi | Wi-Fi signals are `no_device`. They blind no Ethernet path, and the session line does not name them. |
| Retention deletes the day with the event | `kept.rs` keeps the set that was true at the cut. |

## 11. Not verified

- Task 0640 ran small programs on one Mac from a shell. Not checked: a `launchd` service (MT5), a sleep, an outage
  and a cable. linkwatch itself did not run there.
- The Windows sources come from Rust declarations and Microsoft pages only. Nothing ran.
- The share of outages that M18 makes `inconclusive` was not measured. Item 4 should count it: run the local
  sessions with a macOS set, and give the owner the number before the release.
- The case table comes from reading the code. No test ran.
- The 10 % share, the 80 % share and the half of a cluster are estimates, no data.
- The time limits of M18 are the engineering estimates of Linux. The reset time of a Mac or Windows adapter is
  not known. If it is longer than 60 s, the limit of that platform must be longer.
- Whether a second network adapter or the router log is common on a Mac or Windows host is not known. It decides
  how often M18 has a result other than `inconclusive`.
