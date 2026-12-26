# Is the measurer itself good? (spec for task 0639)

Status: accepted by the owner, 2026-12-22: option a for each decision. The analysis steps wait until the collection ends. Task: [tasks/0639](../../tasks/0639-spec-measurer-quality-and-calibration.md).
State of 2026-12-26: steps A1 (0641), B1 (0642) and S3 (0662) are built. The other steps are open (0643 to 0646, 0660, 0661, 0663 to 0666).
Code citations are for master `0cf7f5d5`. Kernel citations `[K..]` are in the section "Sources" (read 2026-12-22, Linux 7.4).
Paths without a prefix are below `crates/`.

## 1. Result in short, and the decisions

Today linkwatch shows a value when it has one. It does not say if the value can be true. In five places an unread value
looks the same as a good one (section 3.2). `calibrate` writes a file that nothing reads.

The proposal:
1. Each signal has one entry in one list (section 5.1). Nine tests run all the time on the stored readings, without a command (section 4).
2. `calibrate` is the same list, run for 60 s by a person who does not want to wait (section 5.3).
3. `calibrate --pair`: two devices side by side for 12 minutes. `compare` then knows which part of a difference is theirs (section 5.4).
4. A doubt about the device is never a fault of the network. It also never clears the network.

Decisions for the owner. The accepted, tried and refused sources (sections 6 and 7) are not decisions here.

| # | Question | Options (recommended first) | Reason for the first option |
|---|---|---|---|
| 1 | What does a conclusion do with a value in doubt? | **a) The value can make a conclusion weaker, never stronger. The report shows it with a mark.** b) It is used as today, with a warning. c) It is dropped. | With b) a false busy share can name a wrong cause. With c) a blind goes away and the report blames the network with more confidence, because of a fault of our adapter. |
| 2 | Do the tests lower Observer Trust? | **a) Only the antenna test, to `caution`, and the time tests as today. All others go to a new report part "This device".** b) Each doubt gives `caution`. | Trust says if the probes are true. A missing retry counter does not change a probe. With b) a Raspberry Pi with `brcmfmac` could never be `clean`. |
| 3 | Must a person calibrate before the first run? | **a) No. The tests run by themselves; `calibrate` is a quick look.** b) Yes. | The lab data show stable usual values without a command (section 5.2). |
| 4 | How do two devices compare themselves? | **a) Each service records a mark in its own session; `compare` finds the pair.** b) The devices talk to each other. | a) needs no open port, no address and no pairing. It also works when a session comes later as a file. |
| 5 | What does `compare` do with the measured offset? | **a) It shows the offset next to the raw numbers. It is valid until the adapter, driver, kernel, band or access point changes, at most 90 days.** b) It corrects the numbers. | The offset has an error of 3 dB or more. We do not know which of the two devices is right. |

## 2. Three words

| Word | Meaning | Who can know it |
|---|---|---|
| **present** | the kernel gave a value | this device |
| **plausible** | the value does not contradict a limit of physics, another value, or its own past | this device |
| **accurate** | the value is near the true one | nobody alone. A second device gives a difference, not the truth. A reference instrument is necessary for the truth. |

All texts say "read", "looks right", "in doubt", "not read" or "not tested yet", never "good". "Looks right" means only that no test failed.
Two devices that agree can both be wrong, for example with the same adapter and driver.

## 3. All signals that a conclusion uses

### 3.1 The table

"Present" has the same start for each row: the platform set does not say `missing` (ADR 0024), **and** the session has a reading.
The second part is necessary: a Linux session writes no set, and "no set" means "the platform can give it", not "it was read".
Tests `Q1` to `Q9` are in section 4. `facts` is `lw-core/src/analyze/stages/facts.rs`.

| Signal | Source, reader in our code | Plausible when | What we cannot know | The conclusion without it |
|---|---|---|---|---|
| probe RTT and loss | ICMP, TCP, DNS probes; path state | Q8; host part of the delay (source A) | driver, firmware and air parts | no path state for this tick |
| `wifi_signal` | nl80211 station; `facts:164`; M3 | Q1, Q4, Q9 | the true level: drivers scale it in their own way; noise is a separate value | M3 gives no blind; cause `weak_signal` absent |
| antennas (new `wifi_antennas`) | nl80211 `CHAIN_SIGNAL`; no reader in `lw-core` | Q3 | a broken cable or a normal direction of the antenna | no text about antennas |
| `wifi_busy` | nl80211 survey; `facts:165`; M1 | Q2, Q9 | who uses the air; activity on other widths; noise below the detection level | M1 gives no blind; cause `busy_channel` absent |
| `wifi_retries` | nl80211 station; `lw-core/src/analyze/ingest.rs:169` | Q5 | which frame, and why | no finding `f_retries`; the text says "not read" |
| `wifi_beacon_loss`, failed frames | nl80211 station; `ingest.rs:173`, `:176`; `detect.rs:347` | Q6: 0 is no proof | if the driver counts at all | "not read" or "0 seen; the driver may not count" |
| `wifi_channel`, `wifi_id` | nl80211; `facts:150`; `lw-core/src/compare.rs:58` | frequency in a known band | a change between two reads (10 s) | no causes `channel_switch`, `roam`; no match by access point |
| `wifi_disconnect` | nl80211 group `mlme`; `facts:145` | reason code in the standard list | if the access point tells the true reason | no "AP side" evidence |
| `power_save` | nl80211; `facts:141`; M4 | event and read agree | what the firmware does by itself | M4 gives no blind; latency line says "not known" |
| `scan_external` | nl80211 group `scan`; `lw-run/src/tick/paths.rs:32` | each start has an end (15 s) | scans that the firmware makes: no event | our own scans only |
| `driver_reset` | kernel log, uevents; `facts:129` | - (an event) | a silent reset of the firmware | suspect absent |
| `link`, `link_events` | rtnetlink; `lw-core/src/classify.rs:37`; `facts:154` | event and tick agree | a drop shorter than the driver reports | no path state; no "cable side" cause |
| cable error counters | `/sys/class/net/*/statistics`; stored, no reader in `lw-core` | Q6 | if the driver counts at all | nothing today |
| `clock_sync` | chrony or timesyncd; `facts:158`; M6 | Q7 | the true offset: only the opinion of the time service | text "not known"; `compare` warns |
| `clock_jump`, `suspend` | wall, monotonic and boot clock; `facts:146`, `:128` | Q7 | steps below 2 s (`lw-run/src/tick/limits.rs:13`) | suspects absent |
| late ticks | `lw-core/src/classify/limits.rs:71` | Q8 | a delay below 1.5 s, until source A | cannot be absent |
| `cpu`, `temperature`, `throttling`, `low_memory` | `/proc`, `/sys`; `ingest.rs:115`, `:121`, `:124`; `facts:135`, `:139` | Q1; the read drops values outside -20 to 150 °C (`lw-sense/src/host/sys.rs:61`) | peaks between two reads | suspects absent; text "not read" |
| `traffic` (own load) | byte and packet counters; `lw-core/src/analyze/ingest/record.rs:103` | Q5: the counters must move while we probe | which program | suspect absent |
| `gateway_mac`, `lease`, `resolvers`, `isp_hop`, `ipv6` | rtnetlink, lease files, TTL probes | format only | a router that hides its hop | network match weaker; M16 |
| speed | `lw-speed`; `ingest.rs:98` | sizes agree (source B) | which part is slow | no speed line |

What a conclusion does for each missing signal on a limited platform is in [platform-signals.md](platform-signals.md) (rule M18).
This spec makes no second rule. On Linux M18 is not used yet (D5 there). So a host with `brcmfmac` (Raspberry Pi) or `iwlwifi` (many laptops)
gives no busy share [K15] [K16] and still gets "network, low" for an outage on a busy channel. The report must say "channel load: not read".

### 3.2 Where "not read" looks like "good" today

| # | Place | Now | After step S1 |
|---|---|---|---|
| 1 | `lw-check/src/calibrate.rs:42`, `nic_error_sum` | an unreadable counter counts as 0 | "not read" |
| 2 | `ingest.rs:176`, `detect.rs:347` | no beacon counter and no loss are both 0 | "not read" or "0 seen; the driver may not count" |
| 3 | `ingest.rs:118` | clock state `None` gives no text | "clock state not known" |
| 4 | `lw-model/src/model/observer_samples.rs:25`, `throttled` | no source and no throttling are both `false` | "throttling not read" when temperature and Pi flags are both absent |
| 5 | `lw-core/src/analyze/stages/observer.rs:149` | absent inputs give no reason, so the level can be `clean` | the level stays; the report adds "N signals not read" |

## 4. The tests

Alarms were counted on the lab session (70 h, 25 151 Wi-Fi readings, adapter with two antennas, driver `mt7921e`) and on the two
private sessions (20 and 11 minutes). All three are from healthy devices, so each alarm there is a false one. **The long data come from one
Wi-Fi driver.** The short sessions do not store their driver and cannot test a 6 h rule. For other drivers the limits rest on the kernel source only.

| # | Test | Limit | Reason for the limit | Alarms measured |
|---|---|---|---|---|
| Q1 | A value is outside its range | signal and antennas: -100 to -10 dBm. (Channel shares are cut to 0 to 100 % when we read them, `lw-sense/src/wifi/mod.rs:365`, so this test cannot see them.) Such a reading is in doubt at once. The signal is in doubt at 10 % of the readings of 1 h | -101 dBm is the heat noise of a 20 MHz channel. -10 dBm is far above each real reading (lab maximum -59). So 0, -1 and positive values fall out: `brcmfmac` uses 0 for "no value" [K16]. 10 %: engineering estimate. | 0 of 25 338 readings |
| Q2 | Receive + send share is above the busy share | by more than 1 point, in 20 % of the readings of 6 h | The three values come from different registers, and `mt76` adds the neighbour networks to receive [K13]. So a small excess is normal. 20 % is ten times the lab maximum of 2.1 %. | 0 of 12 windows (1 h: 0 of 70). With 0 points instead of 1: 12 of 12 |
| Q3 | One antenna is much weaker | more than 15 dB, the same antenna, in 50 % of the readings of 6 h | `iwlwifi` calls an antenna disconnected at 15 dB below the strongest [K14]. 6 h, because the difference changes with people and doors. | 0 of 12 (1 h: 0 of 70). Single readings above 15 dB: below 0.1 % |
| Q4 | The signal never changes | the same dBm in all readings of 6 h, 1080 readings or more, while probes get answers | Longest healthy run: 700 s. In 6 h the most frequent value had 58 % of the readings. | 0 of 12 |
| Q5 | A counter does not move, but it must | retries or own packets: no change in 6 h while probes get answers | The lowest healthy increase in 6 h was 2102 retries. | 0 of 12 |
| Q6 | A counter that can stay at 0 | **no alarm.** Text: "0 seen; the driver may not count" | Beacon loss did not move in 70 of 70 healthy hours, failed frames in 65 of 70. The kernel stops its beacon count when the adapter watches the link itself [K18]. So "it never moves" proves nothing. | beacon loss: an alarm would be false in 12 of 12 windows |
| Q7 | The clock | step above 2 s; not synchronized; state not known (text only) | Built. NTP moves the clock by 0.5 ms per second at most, so 2 s in one tick is a step (`lw-run/src/tick/limits.rs:10`). | steps 0; not synchronized 0 of 25 334 |
| Q8 | Late ticks | 0.1 % `caution`, 1 % `polluted` | Built (`observer.rs:22`, `:24`) | 0 of 507 046 samples |
| Q9 | A signal is often absent | below 90 % of the expected readings while connected | A driver that gives a value gives it each time: 99.9 to 100 % in the lab. 90 %: engineering estimate. | 0 |

What each test does when it fails:
- Q1, Q2, Q4, Q5: the signal is "in doubt" in "This device". **The value works in one direction only** (decision 1): a doubtful busy share of 75 %
  still blinds (M1), but it is no cause `busy_channel`; a doubtful weak signal still blinds (M3), but it is no cause `weak_signal`.
  So a bad adapter never makes the case against the network stronger.
- Q3: the signal value stays in use, because the driver combines the antennas and the strong one rules [K13]. Observer Trust gets `caution`
  with `t_antenna_imbalance`. Text: "One antenna of this device hears much less than the other. Check its cable or its position."
- Q6, Q9: a text only.

Known false alarms and how the limits avoid them:
- **An antenna in a bad direction**, not broken: Q3 cannot tell the two cases apart. So the text says "check", not "broken".
- **10 dB** (task 0223) gave no alarm here, but 2.9 % of the healthy readings reach it. We take 15 dB, which has a source. A rule "the same
  antenna is always weaker" is refused: it was true in 15 of 70 healthy hours.
- **A driver with a constant noise value:** `rtw89` gives a fixed default [K17]. So we do not test noise and use it in no conclusion.

## 5. Calibration

### 5.1 One list for all signals

The enum `Signal` (`lw-model/src/signals.rs:36`) already names 27 signals. It is the base. One function gives the entry of a signal:

```text
quality::entry(signal) -> Entry { tests, on_doubt, pair, kind }
  tests:    range | conflict | one-sided | frozen | stuck (with its witness) | none("reason")
  on_doubt: only_weakens | text | caution(code)
  pair:     unit, smallest offset, largest split | none("reason")
  kind:     device (moves with the device) | place (new at each place)
```

- The function is a `match` without a default arm. **A new signal without an entry does not compile.** `none` needs a reason text.
- Three callers use the same list, with other data: `analyze` (the session), `calibrate` (60 s), `compare` (two sessions).
- The result per signal: `read` (count, expected count, reason), `looks` (`right`, `in_doubt`, `not_tested`), `pair` (offset, or why none).
- New signals: `probe_host_delay`, `tcp_info`, `path_mtu` (the accepted sources) and `wifi_antennas`. The table has the entries with a special
  rule. Each other signal has the tests of table 3.1, the effect "text" and no pair.

| Signal | Tests in the entry | `on_doubt` | `pair` |
|---|---|---|---|
| `wifi_signal` | range, frozen, share read | only weakens | dB: smallest 3, split 8 |
| `wifi_antennas` | range, one-sided | caution | none: each device has its own antennas |
| `wifi_busy` | conflict, share read | only weakens | none: no data from two devices yet; both values are shown |
| `wifi_retries`; `wifi_beacon_loss` | stuck, witness = answered probes; none: 0 is no proof | only weakens; text | none: they depend on the traffic of the device |
| router RTT | late ticks, host delay | as today | ms: smallest 0.5 |
| `probe_host_delay` | range (0 to RTT); frozen (0.00 in all ticks of 6 h) | only weakens | none: it explains the RTT offset |
| `tcp_info` | conflict: `rcv_mss` above `pmtu` | only weakens | none: two speed tests at one time disturb each other |
| `path_mtu` | conflict: result above the MTU of the interface | only weakens | none: a path has one value; both are shown |

### 5.2 The usual values, without a command

For each path, access point and band, `analyze` keeps the median of the hourly medians of the last 24 h: router RTT, signal, busy share.
In the lab the hourly median of the router RTT stayed between 6.50 and 7.17 ms for 71 hours. So one median is a steady base.

The report shows them: "Usual here: router 6.8 ms, signal -64 dBm, channel busy 0.2 %." They are no alarm and no limit. Task 0636 owns the rule "much busier than usual". It is built with its own value for the busy share: `usual_busy_levels` (`lw-core/src/analyze/busy.rs`, [ADR 0025](../adr/0025-a-busy-channel-is-judged-against-its-usual-level.md)): each frequency, all kept data, 30 minutes or more. For the busy share it replaces the 24 h rule above. They belong to the place:
after a move they mix both places for up to 24 h. We cannot see a move with the same access point, so the text names the time span.

### 5.3 `calibrate` alone: a quick look

What a person does: (1) put the device in its final place and stop large downloads; (2) run `linkwatch calibrate`; (3) wait 60 s.

It probes the router as today (5 times per second) and reads the station and the survey each 5 s. It runs the tests that 60 s allow:
Q1, Q6, Q7, Q8 (timer), Q9. For Q2 to Q5 it says "not tested yet". Limits that stay: timer p99 5 ms, loss 1 %, router p99 30 ms on
Wi-Fi and 5 ms on a cable (`lw-check/src/calibrate.rs`). **The 30 ms limit alarms on a healthy Wi-Fi:**
in the lab 260 of 839 groups of 300 probes were above it. New on Wi-Fi: warn when the *median* is 50 ms or more, which is the "degraded" limit
(`lw-model/src/classify_cfg.rs:26`; lab: 0 of 71 hours). A high p99 gives only a text: "The Wi-Fi was uneven in this minute."

The end of the screen, no doubt found:
> This device can measure here. The router answered 300 of 300 times, usually in 6.8 ms. The device woke up in time.
> 21 of 24 signals were read. This adapter does not give: noise, received beacons, expected speed.
> Four tests need 6 hours. The service does them by itself. See `linkwatch analyze`.

> Цей пристрій може вимірювати на цьому місці. Роутер відповів 300 разів із 300, зазвичай за 6,8 мс. Пристрій прокидався вчасно.
> Прочитано 21 сигнал із 24. Цей адаптер не дає: рівень шуму, кількість отриманих маяків, очікувану швидкість.
> Чотири перевірки потребують 6 годин. Служба виконає їх сама. Результат покаже `linkwatch analyze`.

A doubt: "The channel load of this adapter does not look right. linkwatch will not name it as a cause." / "Дані цього адаптера
про зайнятість каналу не схожі на правильні. linkwatch не називатиме зайнятий канал причиною збою."

A busy channel (busy share 20 % or more): "The channel was busy in this minute. Repeat the test later." / "Цієї хвилини канал був
зайнятий. Повторіть перевірку пізніше." Reason for 20 %: in task 0636, 7.9 % of the ticks were bad above it and 0.15 % below it.
No busy share: "We do not know if the channel was busy."

`analyze`, `compare` and Observer Trust do **not** read `calibration.json`. They run the same tests on the session, which has more data.
The file stays a record for a person. It gets `v: 2`, the device identity (5.5) and the state of each signal.

### 5.4 `calibrate --pair`: two devices side by side

What a person does (12 minutes):

1. Put both devices on one table, 20 to 50 cm apart. Connect both to the same Wi-Fi and the same band. Stop large downloads.
2. Run `linkwatch calibrate --pair` on both, within one minute. The linkwatch service must run on both.
3. After 5 minutes the screen says: "Now change the places of the two devices." You have 2 minutes.
4. After 5 more minutes the screen says: "Done. Put the devices back. Then run `linkwatch compare` with both sessions."
   / "Готово. Поверніть пристрої на місця. Потім запустіть `linkwatch compare` з обома сеансами."

How it works:
- The command writes a request file, as `mark` does (`lw-run/src/mark_intake.rs`). The service stores the event `calibration`
  (`phase`: `first`, `swap`, `second`, `done`). No extra probe runs: the session has one tick per second.
- `compare` finds the events of both sessions and takes the time that both share: 4 minutes or more in each half.
- Offset = mean of the two half differences A - B. The change of places cancels the difference between the two spots.
- Error = the larger of (a) the smallest offset, (b) half of the difference between the two halves.

| Value | Smallest offset | Reason | Repeat when |
|---|---|---|---|
| signal | 3 dB | on one device at one place, two 5 minute medians one after the other differ by up to 3.5 dB in 95 % of 838 cases; 10 minutes give 3.0 dB. So a longer test gives almost nothing. | the halves differ by more than 8 dB. Then the error is above 4 dB, half of the step between "degraded" (-67) and "weak" (-75) (`lw-model/src/limits.rs`). One device alone: 3 of 838 |
| router RTT | 0.5 ms | the same count: 0.47 ms in 95 % | - (the error grows by itself) |

It gives no clock offset: a round trip has no absolute time, and a synchronized clock is far better than the 2 s that `compare` allows
(`lw-core/src/compare.rs:43`). This drops `delta_clock_ms` from H5.

`compare` gives no offset, and says why, when: (1) the band or the access point was not the same, because two radios can differ in power;
(2) one half has a busy share of 20 % or more, a scan, or own heavy traffic; (3) a signal is in doubt or not read on one device;
(4) less than 4 minutes are common. Unknown busy share: the offset is given with the words "we do not know if the channel was busy".

How a report changes. `compare` only; `analyze` judges one device and cannot use a difference:

| State | Text in `compare` |
|---|---|
| valid | "At the same place, *laptop* shows a signal 4 dB weaker than *anchor* (±3 dB). So of the 9 dB between the two rooms, about 5 dB come from the place." / "На одному місці *laptop* показує сигнал на 4 дБ слабший, ніж *anchor* (±3 дБ). Тож із 9 дБ різниці між кімнатами на саме місце припадає приблизно 5 дБ." |
| valid, below the error | "At the same place both devices show the same signal (±3 dB)." / "На одному місці обидва пристрої показують однаковий сигнал (±3 дБ)." |
| none | "These two devices were never side by side. A part of the difference can come from the devices." / "Ці пристрої не порівнювали поруч. Частина різниці може бути через самі пристрої, а не через місце." |
| old | "The side-by-side test is no longer valid: *laptop* has a new kernel. Repeat it (12 minutes)." / "Порівняння поруч уже не дійсне: на *laptop* нове ядро. Повторіть його (12 хвилин)." |

The offset never changes a number, a rank, an incident or a point status (`lw-core/src/pack_rules/point.rs:34`). When the raw signal is
"weak" and the offset could explain it, the text says so.

### 5.5 How long a result is valid

| Change | Usual values (5.2) | Offset of a pair (5.4) |
|---|---|---|
| the device moved | new values after 24 h | **stays valid**: it belongs to the devices |
| another access point or band | a separate value for each | not valid there |
| new adapter, driver or kernel | start again | not valid |
| new antenna or loose cable | Q3 can show it | **we cannot see it.** So the limit is 90 days (engineering estimate; a repeat costs 12 minutes) |
| channel busy during the test | the median of 24 h hides it | refused at the test |
| new firmware file, same kernel | not known | **not known**: the version needs `ethtool` (`ioctl`); not built |

The identity is new data in `meta.json` (built, task 0662): `adapters`, a list with one entry per interface and change: `since`, `kernel`
(release), driver name, driver version (most drivers give none), bus type, vendor and device number, count of antennas. The kernel is in each
entry because one session can go on after a reboot into another kernel. An adapter that is changed during the session adds an entry.
An old session has none, so an offset is not used with it: "the adapter is not known".
`compare` keeps the found offsets in `<data_dir>/pairs.json`: two `host_id` values, both identities, band, a salted hash of the access
point, date, offsets and errors. So later sessions do not need the test. A newer test replaces the old entry. When the file cannot be written,
`compare` says so and still shows the result.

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
| Rust | `nix` 0.32 has `Timestamping`, `ScmTimestampsns` and no name for `TX_SCHED` (`from_bits_retain` takes the bit). No `unsafe`. Built (0641). |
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
| Rust | `sockopt_impl!` with the type `[u8; 232]`, read by offset. **Not `libc::tcp_info`:** its size follows the libc version, and `nix` stops the program (`assert_eq!`) when the kernel returns another length. Read the kernel release once; below 5.4 do not ask. Built (0642). |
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
- `out_of_order / segments_in`: data segments of the download came after a gap, so an earlier segment was late or lost: on the way, **or in this host**.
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
| A1 | time stamps: read and store `host_ms`; the option socket that stays open | new `lw-sense/src/probe/stamp.rs`, `stamp_other.rs`; `probe/icmp.rs`, `probe/icmp6.rs`, `probe/icmp/errqueue.rs`; `lw-model/src/model/probe.rs`, `MultiResult` in `lw-model/src/model.rs`; `multi` in `lw-run/src/tick.rs`; TS types | reply stamp 40 ms before the read gives `host_ms` 40; no stamp gives no field; a stamp after the read gives no field |
| B1 | `TCP_INFO` in the probe and the speed test | new `lw-sense/src/probe/tcp_info.rs`, `tcp_info_other.rs`; `probe/tcp.rs`, `probe/tcp6.rs`; `lw-speed/src/lib.rs` (one call); `lw-model/src/model/speed.rs` | 232 bytes with `out_of_order` 7 at offset 224 give 7; 104 bytes give no field and no stop of the program |
| C1 | path MTU at each level, second internet target, `short_answers` | `lw-sense/src/probe/pmtu.rs`, `errqueue.rs` (after A1); `lw-run/src/tick/trace_trigger.rs`, `trace_task.rs`; `lw-model/src/model/trace.rs`; `docs/design/path-trace.md` §4 | an answer of 64 bytes to an echo of 1500 counts as short, not as answered in full; at level `basic` one probe runs after the start |
| A2 | readers of `host_ms`: `t_host_delay`, `HostDelay` | new `lw-core/src/analyze/stages/host_delay.rs`; `stages/observer.rs`, `attribution/candidates.rs`, `attribution/limits.rs`; texts | router RTT 60 ms with `host_ms` 45 is explained by the host; with no field it is judged as today |
| C2 | finding `f_pmtu_silent` | new `lw-core/src/analyze/path_mtu.rs`; texts | the same rows with one target only, or with a "too big" message, give no finding |
| B2 | speed line and evidence of the speed findings | new `lw-core/src/analyze/speed_tcp.rs`; report texts | a test with 40 of 1000 out of order shows "40 of 1000"; a session with no field shows no such text |

Reason for the order: A1 answers "was it the host?" for each second, and its data must collect before A2 can have a tested limit.
A1, B1 and C1 store data only and change no golden file. A1 and C1 both change `errqueue.rs`, so C1 comes after A1.

## 7. Other sources, and what we refuse

### 7.1 Ranking

"Size": S is one small branch, M is two to three. Load on a Raspberry Pi is an estimate from the count of reads; nothing was measured there.

| # | Source | Value for a verdict | Load | Permission | Privacy | Size | Answer |
|---|---|---|---|---|---|---|---|
| 1 | time stamps of our probes (A) | high: "was it the host?" for each tick | low | none | own packets | M | **accepted**, section 6 |
| 2 | path MTU (C) | medium: names a fault that small probes never see | very low | none | role only | S | **accepted**, section 6 |
| 3 | `TCP_INFO` of our connections (B) | medium for speed, low for outages | very low | none | own connection | S | **accepted**, section 6 |
| 4 | Wi-Fi acknowledgement of our own probe (`SO_WIFI_STATUS`) | high if it works: "the access point did not get this packet" against "lost behind it" | low | none seen in the source [K20] | own packets | S for a trial | **trial**; 0559, which it was to join, is dropped. Driver support is not checked. |
| 5 | monitor mode | high: airtime per network | high | see 7.3 | headers of other people's frames | M | **trial first**; task 0559 is dropped |
| 6 | connection quality events (`CQM`): beacon loss, 50 packets without answer [K19] | medium: a time stamp for a radio fault | none (events) | none | none | S | **goes first**, because it costs least (task 0649). The group `mlme` is already open; the parser drops them. |
| 7 | queue statistics of the interface (`RTM_GETQDISC`) [K21] | low: own upload waits (part 2 in 6.1) | very low | none | counts | S | later, only if source A shows a need |
| 8 | TCP retransmissions of the whole host | low: all programs and all paths in one number | built (`tcp_retrans`) | none | counts | - | stored; **no conclusion may use it** |
| 9 | hardware time stamps | medium | low | `CAP_NET_ADMIN`, changes the adapter for all programs [K4] | own packets | M | **refused** |
| 10 | list of all connections (`sock_diag`) | low | medium | none | shows what each program talks to | M | **refused** |
| 11 | capture of all packets | see 7.2 | high | `CAP_NET_RAW`, `AF_PACKET` | content and addresses of other people | L | **refused** by the owner |

[platform-maximum.md](platform-maximum.md) (task 0640) owns the order of row 6 (kernel notices, task 0649: goes first, because it costs least) and row 7 (queues, task 0651: waits for the data of source A).

### 7.2 Compared with a packet capture tool

| A capture tool sees | Do we need it? | How we get it without a capture |
|---|---|---|
| each packet of each program, with content | no | - |
| the exact time of a packet at the kernel | yes, for our probes | source A |
| retransmissions and wrong order of each connection | only as "packets get lost" | source B for our connections |
| "too big" messages | yes | source C, error queue |
| DNS, ARP, DHCP and router messages | changes, time and result only | our DNS probe, rtnetlink, lease files, neighbour table |
| Wi-Fi frames of our link (monitor mode) | lost and repeated frames | station counters; source 4 as a trial |
| frames of the neighbours, airtime per network | yes, as sums | busy share now; no task for more (0559 is dropped) |
| noise that is not Wi-Fi | yes | neither tool can name it. Busy share without received frames is a hint. |

So a capture adds one thing that we need: who uses the air. The trial of monitor mode answers that.

### 7.3 Facts for the trial of monitor mode (0559)

Task 0559 is dropped. These facts stay for a later trial.

- A monitor interface needs `CAP_NET_ADMIN`; the unit has it. To read frames needs `AF_PACKET` and `CAP_NET_RAW` [K22]; the unit gives neither
  (`deploy/linkwatch.service:46`). A second process with its own rights is safer than more rights for the service.
- On `mt7921e` a monitor turns off the power saving of the adapter, its deep sleep and its beacon filter [K23]. **So the trial changes the
  thing that we measure.** Compare the usual values with and without it before any use.
- `iw phy` lists monitor mode for this adapter. If it works beside a connection: not tried.

## 8. The context of each source and test

Columns: **a** what calibration tests, and the effect of a valid, old or absent result; **b** Linux / macOS / Windows (`+` given, `n` not built,
`-` no source found, `?` not checked); **c** what a second device adds; **d** cable, Wi-Fi, or both on one host; **e** absent data;
**f** a change over time; **g** load on a weak host and privacy. Row numbers are those of sections 4 to 7.
"Self": the test runs on the session itself, so no result is old, and "absent" means "not tested yet". The code of the tests is portable; on macOS and
Windows only the readings are missing.

| Row | a | b | c | d | e | f | g |
|---|---|---|---|---|---|---|---|
| Q1 range | self; doubt: only weakens | + / n / n | nothing | Wi-Fi | "not read" | each reading alone | no load; no private data |
| Q2 busy against receive | self, 6 h; doubt: only weakens | + driver / - / ? | both busy shares side by side on one channel: a large difference means that one driver is wrong; no limit yet | Wi-Fi | no survey, or no receive value: "not tested". `brcmfmac` and `iwlwifi` (mvm) give no busy share during a connection [K15] [K16] | new window after a new channel | 3 sums per window |
| Q3 antennas | self, 6 h; doubt = `caution` | + driver / - / ? | the pair offset shows the loss in dB; the same doubt on both devices: probably the place | Wi-Fi | one antenna or no values: "not tested" | a move changes it; the window forgets after 6 h | 2 counts |
| Q4 frozen signal | self, 6 h; doubt: only weakens | + / n / n | the other device moves at the same time | Wi-Fi | "not tested" | new window after a new access point | smallest and largest value |
| Q5 stuck counter | self, 6 h; doubt: only weakens | + driver / - retries, n bytes / ? | nothing: traffic differs | both (own packets); retries only Wi-Fi | "not read", never 0 | restart of the driver resets the count | 1 value |
| Q6 counter at 0 | no test is possible; text | + driver / - / ? | the other adapter counts losses in the same minute: ours may not count | Wi-Fi: beacons, failed frames; cable: error counters | "not read", never 0 | a new driver can start to count | none |
| Q7 clock | self; `t_ntp` as today | + / n / n | a common outage at two times shows a wrong clock | not applicable: one clock per host | "clock state not known" | each reading alone | built |
| Q8 late ticks | 60 s timer test, then self | + / n / n (portable code) | a late host and a second device with good ticks: the host was late, not the network | both paths of one host are late together | cannot be absent | each tick alone | built |
| Q9 share read | self, 1 h | + / n / n | nothing | both | this test is the answer | new count after a restart | 1 count |
| A host delay | range and frozen; valid: part 1 + 6 known; none: "not measured" | + / n / n | explains a pair offset of the RTT: the host, or not | both; two paths late together = the host | field absent | a new kernel: new window | 1 call more per echo; own packets |
| B `TCP_INFO` | sizes agree; none: no speed evidence | + / n / n | wrong order on one device only: its radio or host, not the line | both: a cable test beside a Wi-Fi test separates the line from the air | field absent | each test alone | 1 call; own connection |
| C path MTU | not above the MTU of the interface | + / n / n | the same loss from a second device: not this host | both: cable and Wi-Fi lose the same size = in the router or behind it | no event = "not measured" | runs again after a link change | 54 packets; role only |
| usual values (5.2) | they are the base; none in the first hour | + / n / n; busy share: - / ? | a second place, not a second opinion | a separate value per path; the cable shows the RTT without the air | the row is absent | 24 h; both places mix after a move | 3 values per hour |
| pair offset (5.4) | valid: shown; old or none: said in words | + / n / n (event and request file are portable) | **it is the second device.** Another adapter or platform: valid. Another band: refused | signal only Wi-Fi; RTT per path of the same kind | "never side by side" | section 5.5 | no extra probe; random `host_id` and a salted hash |
| 4 Wi-Fi acknowledgement (trial) | not applicable before the trial | ? / - / ? | loss before the access point on one device only: its radio | Wi-Fi | not known; never "delivered" | not applicable before the trial | 1 message per probe; own packets |
| 5 monitor mode (trial) | usual values with and without it | ? / ? / ? | a second adapter or host can listen while the first measures | Wi-Fi; the cable path then shows if the trial disturbs | "not measured" | not applicable before the trial | high; headers of other people: only sums (0559) |

**One host with a cable and Wi-Fi at the same time** is its own reference for the time and the router: one clock, one tick, one kernel. If the
cable path is good in the same second, the router, the line and the host (without its Wi-Fi adapter) were good. It is no reference for the signal, the antennas or the busy share.

## 9. Steps

Rules for all steps: **no web UI work**. A step gives data, analysis, CLI and Markdown texts (English and Ukrainian), and only the types and
strings that a gate needs. The context of a step is the row of its source or test in section 8. Steps A1 to C2 are in section 6.5.
They can start before S1; S1 then registers their signals.

| Step | Content | Files that it owns | The row that fails without it | Size |
|---|---|---|---|---|
| S1 | the list (5.1); Q1, Q6, Q7 text, Q9; the five places of 3.2; the report part "This device" | new `lw-core/src/quality.rs`, `quality/{entry,checks,limits}.rs`; `lw-model/src/signals.rs`; `analyze/ingest.rs`, `analyze/markdown.rs`; texts | a signal of -1 dBm gives "in doubt", not "strong"; no beacon counter gives "not read", not 0 | M |
| S2 | the 6 h tests Q2 to Q5; `t_antenna_imbalance` | `quality/window.rs`, `stages/observer.rs`, texts. After S1. Task 0600 step 3 then drops this reason. | busy 75 and receive 90 for 6 h: M1 still blinds, and no cause names the channel; 5 minutes of it: the cause stays | M |
| S3 | device identity in `meta.json` | `lw-model/src/model/session_meta.rs`, new `lw-sense/src/adapter_id.rs`, the caller in `lw-run/src/session_run.rs`; redaction for guests and the support pack | an old session gives "adapter not known", not "same adapter" | S |
| S4 | `calibrate` alone on the list; the texts of 5.3; the Wi-Fi limit | `lw-check/src/calibrate.rs`, `src/cli/calibrate.rs`, texts; `lw-check` gets the dependency `lw-core` (ARCHITECTURE §3.0). After S1, S3. | an unreadable error counter gives "not read"; Wi-Fi with p99 40 ms and median 7 ms gives no warning | S |
| S5 | `calibrate --pair`: request file, event `calibration`, screen | `src/cli/calibrate.rs` (after S4), new `lw-run/src/calibration_task.rs`, `lw-model/src/model.rs` (event), `testdata/compat/cli.txt` (one new line) | a stopped service gives an error text, not "done" | M |
| S6 | `compare` reads the pair; `pairs.json` | new `lw-core/src/compare/offset.rs`, `lw-store/src/pairs.rs`; texts of the comparison and the support pack. The CLI and the web API use one function. After S2, S3, S5. | halves +10 and +2 dB give 6 ± 4; the same with a new kernel give "no longer valid"; no number of a row changes | M |

Order: S1, S2, S3, S4, S5, S6. Reason: S1 stops the wrong "good" first, and each later step needs its list. S1 adds one new part to each golden
snapshot; S2 to S6 change no golden file, or the step explains each entry.

### For the UI pass at the end

One table "This device" (signal, read, looks right, compared). The mark "in doubt" beside a value; never a green mark for "not read". The pair
test with a clock and the message "change places now". The offset beside the signal of a point in the comparison.

## 10. Rules, hard cases, and what was not checked

| Hard case | What happens |
|---|---|
| a driver without survey | Q2 "not tested"; "channel load: not read"; never "quiet channel" |
| receive above busy | up to 1 point is normal; above it for 20 % of 6 h: the busy share is in doubt and can only weaken a conclusion |
| one antenna, or no antenna values | Q3 does not run: "not tested: one antenna"; no alarm; Observer Trust does not change |
| a USB adapter with -1 or one constant value | -1: Q1, each reading. A constant such as -60: Q4 after 6 h. Until then "not tested yet" |
| a laptop that moves after the test | the pair offset stays valid; the usual values follow in 24 h and the text says so |
| a busy channel during the test | 20 % or more: the result is refused with "repeat"; no busy share: "we do not know if it was busy" |
| a new driver or kernel | the offset is not valid; the tests start again |
| two devices on different bands or access points | no offset for the signal, with the reason |

Invariants. Device and network stay apart: a test gives a text, a weaker conclusion or `caution`; no test makes a network fault, and no
network fault makes a doubt. A value is never "good" because it is there: a state "right" needs a test that ran and did not fail.

Not checked:

1. Other drivers than `mt7921e`: no field data. The limits Q1 to Q5 rest there on kernel source or on estimates.
2. Two devices side by side: no data. The errors of 3 dB and 0.5 ms come from one device at two times. The distance of 20 to 50 cm and the
   change of places are engineering practice, with no source here. S5 must record one pair before S6 fixes the limits.
3. Nothing was compiled, and no load was measured on a Raspberry Pi. If `SO_WIFI_STATUS` works with a ping socket and `mt7921e` is not known.
4. macOS and Windows entries come from [platform-signals.md](platform-signals.md) and the SDK headers, not from a run.
5. The survey values of `iwlwifi` (mld), `ath10k` and `ath11k`.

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
- [K13] below `drivers/net/wireless/mediatek/mt76/`: `mac80211.c` (`mt76_get_survey`, `mt76_rx_signal`), `mt792x_mac.c` (`cc_rx`, noise 0).
- [K14] `drivers/net/wireless/intel/iwlwifi/dvm/calib.c`, `iwl_find_disconn_antenna`; `dvm/dev.h`, `MAXIMUM_ALLOWED_PATHLOSS`.
- [K15] `drivers/net/wireless/intel/iwlwifi/mvm/mac80211.c`, `iwl_mvm_mac_get_survey`: entry 0 has receive and send time only;
  `SURVEY_INFO_TIME_BUSY` comes only from a channel survey for access point mode (`iwl_mvm_mac_get_acs_survey`).
- [K16] `drivers/net/wireless/broadcom/brcm80211/brcmfmac/cfg80211.c`, `brcmf_cfg80211_dump_survey` (`-EBUSY` while connected),
  `brcmf_cfg80211_get_station` (antenna value 0 is skipped; no retries, no beacon loss).
- [K17] `drivers/net/wireless/realtek/rtw89/mac80211.c`, `rtw89_ops_get_survey`, `RTW89_NOISE_DEFAULT`.
- [K18] `net/mac80211/mlme.c`, `beacon_loss_count`; `mt76/mt7921/main.c`, `IEEE80211_VIF_BEACON_FILTER` and connection monitor.
- [K19] `include/uapi/linux/nl80211.h`, `nl80211_attr_cqm`; `net/mac80211/status.c`, `STA_LOST_PKT_THRESHOLD`.
- [K20] `net/core/sock.c`, `case SO_WIFI_STATUS`; `net/mac80211/tx.c`, `status.c` (`ieee80211_report_ack_skb`).
- [K21] `net/sched/sch_api.c`, `RTM_GETQDISC`. [K22] `net/wireless/nl80211.c`, `NL80211_CMD_NEW_INTERFACE`; `net/packet/af_packet.c`, `packet_create`.
- [K23] `drivers/net/wireless/mediatek/mt76/mt7921/main.c`, `mt7921_sniffer_interface_iter`.
