# How the open features work together (design for task 0654)

Status: accepted by the owner, 2026-12-22: option a for each decision, but D2 never delays a collector. Task: [tasks/0654](../../tasks/0654-how-the-features-work-together.md).
State of 2026-12-26: 0628, 0636, 0641, 0642, 0648, 0649, 0650, 0662 and 0668 are built. 0600 is in work. 0559 is dropped.
Base: master `077361af`, and the branches of tasks 0636, 0600 (step 1) and 0628 as they were on that day.
This document says who decides when two specs speak about the same second. Nothing here was run: it comes from reading the code, the branches and the specs.
Dropped task ids in this file: 0407 is now 0678 and 0679; 0230 is now 0670 to 0674 (proof: 0755); 0231 is now 0674 and 0675 (proof: 0755); 0653 is now 0685 and 0686; 0232 is dropped (the owner postponed the upload test).

## 1. Result in short

1. **Four kinds of evidence, one order.** An *act* decides. A *witness* limits the place. A *condition* makes a reason likely, or
   makes the report say "cannot judge". A *symptom* is only shown. Most conflicts come from a symptom that is used as an act.
2. **A blind needs "the air was full". A cause needs "the air was full because of others".** (Accepted for task 0636.)
3. **More evidence must not make the blame of the network stronger, unless it is an act or a witness.** Two rules of today break this:
   a timeout counts as an act of the access point, and own traffic of 1 to 10 Mbit/s removed the busy readings (0636 has corrected it).
4. **The first sentence is the weakest part.** In the real case of task 0636 all analysis is correct, and the person still
   reads "19 incident(s) could not be attributed". Tasks 0655 and 0658 correct the headline.
5. **An adapter that stops can still blame the network.** The driver reports it 5 s or more later, and a late reset reads as a
   "consequence". The transmit watchdog count (0650, built) can correct this, but only with its own time rule (0659).
6. **A part of the list changes no sentence.** Section 8 names what to stop, merge or delay.

## 2. Words

| Kind | Meaning | Members |
|---|---|---|
| **act** | a party did something, and it says so itself | router log, WAN down, new public address; the access point ended the connection; exact channel change; crash dump, "interface gone", transmit watchdog; suspend; clock step |
| **witness** | another measurement of the same second | the router answered; another path; another device |
| **condition** | a state that can cause an outage | full channel, weak signal, one weak antenna, own load, late host, power save, low memory, heat, change to battery |
| **symptom** | an effect that several causes give | timeout, no beacon, no acknowledgement, retries, low rate, a restart of the connection, a scan after the loss, a full queue, a slow answer |

## 3. The scenarios

Each scenario gives the full text that a person must read at the top of the report. New Ukrainian texts are in section 9. "Now" is what master says, or master with the finished branches. The number after a sentence is the task that gives it; "exists" = in the code now.
**Test** is the fixture of task 0657: a generated session, and a file with the exact sentences in both languages.

### S1. The channel was busy for 30 minutes (the real case of 0636)

Linux, one device, Wi-Fi only, no calibration. From 12:00 to 12:30 other devices fill the channel: 24 % busy, 0.1 % is usual.
19 short outages, all in this half hour. The router does not answer in them. The rest of the day is good.

> 19 outage(s) came while the Wi-Fi channel was much busier than usual (24% instead of 0.1%). This is the likely reason. The report does not judge the router or the line in this time. *(0655)*
> wlo1: the Wi-Fi channel was much busier than usual from 12:00 to 12:30: 24% of the time, 0.1% is usual, with little traffic of this computer. In this time 5.3% of the measurements failed, in the other time 0%; very late answers on an idle link: 4. The busy channel is a likely reason, not a proven one. *(0636)*

- **Before 0636:** master blamed the network and said "19 of 19 outages start between 12:00 and 12:59". With 0636 (built) this pattern is gone (it
  counts only outages of the network), and the first sentence is "19 incident(s) could not be attributed — see the limits listed in the report."
- **Not in the report:** an hour pattern, a source of the load ("the neighbours"), a request to the provider.
- **Each incident row** has one line with the reason. The router and the line are one row, not two equal ones (0655).
- **Monitor mode** could name the network that uses the air. Its trial (0559) is dropped. No other feature can. That is the only sentence that monitor mode adds.
- **Test:** 24 h of 1 s ticks, survey each 10 s, 19 gaps of 5 s. Control: the same gaps at 0.1 % busy give `network`, `low`.

### S2. A weak host, a full queue and a full channel

A small Linux computer, Wi-Fi only, old calibration. A backup sends 4 Mbit/s from 21:00 to 21:20. The channel is 85 % busy, a part of it
is the backup. 3 % of the ticks are late. Six outages of 4 s: late ticks fill three of them (80 % or more), and the other three have none.

> 3 outage(s) came while the Wi-Fi channel was full (85% busy). A part of the load can be this computer. The report cannot say whether the Wi-Fi, the router or the line failed. *(0655)*
> This computer caused 3 more outage(s): it was too slow to measure in time. *(0658)*
> 3.0% of probe ticks were late (host CPU or disk stalls). *(exists, `t_overrun`)*

- **Who decides:** the late host first, for the outages that it covers to 80 %. The full channel then blinds the others. No outage has two reasons.
- **Counted once:** a late tick and a large `host_ms` of the same tick are one event. `t_host_delay` counts only ticks on time (0644).
- **The queue (0651) is a witness for own load, no new suspect.** 4 Mbit/s is below the 10 Mbit/s of `self_traffic`. A later reader may use
  a growing queue in place of that limit. Then the three blind outages become outages of this computer. Without the queue data
  the answer stays "cannot say", so the missing value is never good news.
- **`brcmfmac`** (built-in Wi-Fi of a Raspberry Pi) gives no channel load. Then the first sentence is the one of owner decision D1.
- **Load of linkwatch itself:** task 0601 measures it. A late tick that linkwatch causes is a fault of this computer too.
- **Test:** S1 generator with own traffic 4 Mbit/s and late ticks. Rows: no late ticks → 6 blind; no channel data → `network`, `low` and the sentence of D1.

### S3. The adapter stops for 8 seconds while the router works

Linux laptop, USB Wi-Fi adapter, a good cable. The adapter stops at 10:00:00. The driver notices it at 10:00:05 (watchdog), resets the
adapter at 10:00:06, and the connection is back at 10:00:08.

> The network was healthy. This computer caused 1 outage(s): its network adapter stopped. *(0658)*
> The network adapter of this computer stopped sending at the start of the outage. Its driver reported this. *(0659; 0650 is built)*

- **Now:** the reset came 6 s after the start, and the limit is 5 s (1.5 ticks for "interface gone"). So the report says "The driver reset came
  6 s after the outage began: a consequence, not the cause", and the headline is "Ethernet stayed stable while Wi-Fi failed — issue is on the wireless hop."
- **Rule:** a watchdog count that grows says that the adapter did not send for the watchdog time *before* the count. So the outage starts
  inside that time. The count needs a window backwards; a crash dump or a reset keeps the present window.
- **One family:** watchdog, crash dump, `driver_reset`, `driver_reset_soft` are signs of one fault. The strongest gives the one line. They never add up.
- **Wi-Fi only:** the same first sentence. Now, also when the reset is recognised, the headline is "Monitoring a single path cleanly": it hides the outage (0658).
- **The change to battery** at the same time (0600 step 2) is a condition. The adapter sign is an act and wins.
- **macOS, Windows:** no such sign. The incident is `inconclusive` for up to 60 s (0629), as in S9.
- **Test:** three rows with the count at +5 s, no count, and a count with a router that answered: observer; network; network.

### S4. The router is down, with cable and Wi-Fi on one host

Linux, cable and Wi-Fi. The router restarts at 03:00 for 90 s. The Wi-Fi association times out, the cable loses carrier, then the system scans.

> All monitored paths failed at the router — router rebooted, stalled, or LAN stopped responding. *(exists)*
> The cable lost its link at the same time as the Wi-Fi: the router, its switch or its power went down. *(0656)*

- **Now:** the cable incident says "check the cable, the port and the network card", although both paths failed. The advice is wrong here.
- **Rule:** when another path failed too, a sign of one path (carrier loss, timeout, no beacon, CRC errors) is a line, and the advice is about the common part.
  `nic_errors` has this rule in its spec already (4.2, row 2). Carrier loss gets the same one.
- **The scan** starts after the loss: a symptom (0600 step 1). **The adapter** is not blamed, because the other path failed too.
- **macOS:** the same sentence. A second path that failed excludes each fault of one adapter (0629, case 13).
- **Test:** `synthetic-router-reboot` with a timeout, a carrier loss and a late external scan added. The headline must not change.

### S5. The line is down behind the router, in a busy evening

Linux, Wi-Fi only. The provider drops the connection for 4 minutes at 20:10. The router answers all the time. The channel is 75 % busy.
After the outage the public address is new.

> The one path reached the router but failed at the provider's first hop: likely the line. With one path, the router itself is not excluded. *(exists)*
> The line has a new public address after this outage: the router had to connect to the provider again. *(0600 step 4)*

- **The full channel blinds nothing here:** the radio carried the answers of the router (ADR 0010).
- **Now:** the incident still lists "The Wi-Fi channel was 75% busy" as a *cause*. With proof beyond the router it is no cause (0656). Same for a weak signal.
- **Cable beside it:** "All paths reached the router but failed at the ISP hop — issue is on the access line." *(exists)*
- **Test:** ISP hop and internet silent, router good, busy 75 %. Row two: no public address data gives the first sentence only.

### S6. A bad cable beside a good Wi-Fi

Linux, cable and Wi-Fi. The cable gives damaged frames and three outages of 3 s. The Wi-Fi is good.

> Wi-Fi stayed up while the wired path failed — check Ethernet cable or port. *(exists)*
> The cable path received damaged frames at this time. Check the cable, the router port and the network card of this computer. *(0221, only after its hardware check)*

- **The first sentence exists without task 0221.** The error count adds confidence and one line. So steps E2 to E6 wait for the check with a real bad cable (E7).
- **The sentence that nothing else gives** is about no outage: "The cable runs at 100 Mbit/s, and both ends can do 1000 Mbit/s." After E7 this comes first.
- **Not counted twice:** a transmit watchdog on the cable in the same second is an act of this computer and wins over CRC errors.
- **Cable only, no Wi-Fi:** the outage is `network`, `low`, and the line about damaged frames is the only hint. This is the best case for 0221.
- **Test:** CRC count 1200 in one interval. Row two: carrier loss in the same interval gives the carrier line only.

### S7. The laptop moved to another room after the calibration

Linux laptop, Wi-Fi only, same access point. Valid calibration in the old room. At 14:10 a person pulls the power cable and moves. The signal goes from -58 to
-77 dBm. The connection stops for 2 s at the change of power, and three times for 12 s in the new room.

> 3 outage(s) came while the Wi-Fi signal was weak (-77 dBm). Put this device closer to the router, or use a cable. The report does not judge the router or the line in this time. *(0655)*
> This computer probably caused 1 more outage(s): it changed to battery power. *(0658, 0600 step 2; "probably" for a weak suspect, without it for a strong or confirmed one)*

- **The calibration stays valid:** it is about the device, not about the room. The report says nothing about it.
- **The usual busy level belongs to the place.** It covers the whole session. In the new room another neighbour can be louder. Then each outage reads as
  "much busier than usual" until half of the session is from the new room. Correction (after 0636): a busy time of more than 24 h is the new usual level.
- **Battery is no quality problem.** The laptop measures well on battery. No line and no lower trust for it (section 5, X7).
- **Limit of a change of power:** 15 s, as the other weak suspects, not 30 s. At 30 s it would take the 12 s outages from the weak signal.
- **Test:** signal step, `ac_power_lost`, 4 gaps. Row two: the first weak outage starts 3 s after the change and lasts 40 s: `inconclusive`, not this computer.

### S8. Two devices in two rooms, one with a bad antenna

Two Linux devices, Wi-Fi only, `living room` and `bedroom`. In the bedroom one antenna hears 22 dB less than the other for days. The signal there is 14 dB
weaker, with 5 local outages. The side-by-side test is from before the antenna failed.

> bedroom: 5 outage(s) came while the other device stayed online. The reason is the place or the device itself. *(S6)*
> One antenna of the device in bedroom hears much less than the other. Check its cable or its position, then compare again. *(S2, S6)*
> The signal in bedroom is 14 dB weaker. A part of this can come from the antenna, not from the room. *(S6)*

- **Now:** "bedroom: 5 local outage(s) happened while other active observer(s) stayed online — Wi-Fi issue at this point." This sends the person to the room.
- **The old side-by-side test is not valid**, although the device, the driver and the kernel are the same. Rule for S6: the antenna test (Q3) must have the same result
  at the test and now. Without this rule the report takes the loss of the antenna for the loss of the room.
- **One owner:** `t_antenna_imbalance` belongs to S2 (15 dB, half of 6 h); 0600 step 3 drops its version (10 dB). `compare` reads only `polluted` now: it must read this doubt too.
- **Test:** two generated sessions, one with antenna values -60 and -82. Row two: both devices have the doubt → "the place is the likely reason".

### S9. A Linux host and a Mac at the same time

Both on Wi-Fi only, same network, no side-by-side test. The Wi-Fi of the router stops for 2 minutes. The Mac cannot tell its adapter state or the channel load.

> 1 shared outage(s) hit every active observer at the same time — router, cable line, or ISP problem. *(exists, for this case 0648 and 0630)*

The report of the Mac alone:

> 1 outage(s) cannot be judged: this computer does not report the state of its network adapter and the channel load. A cable or a second device would show the reason. *(0629, 0655)*

- **0648 (built) had to come before 0630:** macOS gives the same false router address in each home. Without 0648 two homes would be "the same network".
- **Without 0630** the Mac counts as "stayed up", and the outage becomes a false fault of the Linux place.
- **One join rule for all inconclusive incidents** (X9), not only for a missing signal. In S1 with two devices both incidents are `inconclusive`, and `compare` says nothing.
  It must say: "2 devices lost the connection at the same time, so this was not a fault of one device. The Wi-Fi channel was busy: the air or the router is the reason." *(0630)*
- **Values with one name and two meanings** (retries, noise, rate) are not compared (0652). **Windows** is as the Mac, with other names from its signal set.
- **Test:** the fixtures of 0630, and two sessions with a busy channel. Control: two homes with the false router address are never the same network.

### S10. Pages and the VPN stop, but the ping is good

Linux, cable and Wi-Fi. A device behind the router drops packets above 1420 bytes and sends no message. A VPN carries the traffic of the programs.

> No outages, but large packets get lost behind the router. Some pages or VPN connections can stop. *(0645, needs 0643)*
> Programs on this computer used a VPN for 98% of the time. linkwatch measured the connection below the VPN. A fault inside the VPN does not show here. *(0600 step 2)*

- **Now, and in the spec:** the headline is "All monitored paths are healthy with no drops recorded." This contradicts the finding and the person. The finding stays no verdict, but it
  takes the first sentence, as `degraded` and `gateway_silent` do (`caveat` in `verdict/mod.rs`).
- **The VPN blinds nothing.** Each probe is bound to its interface (`probe/bind.rs`), so it does not use the default route. The planned text "probes went through a VPN: the
  provider and the line cannot be judged" is false for this program (X6).
- **Test:** 1500 lost and 1400 answered, two targets, two times. Row two: one target only gives the healthy sentence. Row three: VPN and a line outage: the line sentence of S5 stays.

### S11. The slow evening that repeats, and the one that came once

Linux, cable and Wi-Fi, 5 days, no large own traffic. From 18 to 24 h the delay to the provider rises from 12 to 60 ms on each day. The router stays at 3 ms. No outage.

> No outages, but the connection was slow in the evening on 5 of 5 days. *(0227)*
> In the evening the delay to the provider rises from 12 to 60 ms, and the delay to the router stays at 3 ms. The slow part is the line or the network of the provider. *(0227)*

If only one evening was slow: **no such sentence.** One evening is no pattern.

- **Now** `f_evening_rtt` needs no number of days. One slow evening gives "shared-line/ISP congestion", and the support pack can ask the provider about it. So 0637 also limits this finding,
  and 0227 later *replaces* it (and its use in `pack_rules/evening.rs`). Two findings for one evening are not permitted.
- **One rule "it repeats":** 3 days, one constant, owner 0637. Used by the hour pattern, the evening drops, the evening delay, the evening speed and the support pack.
- **A slow Wi-Fi evening** says "the Wi-Fi channel is busier in the evening", never "the neighbours": the channel load has no name on it. When 0636 names the same time, 0227 adds only "on 4 of 5 days".
- **The late host:** late ticks and ticks with a large `host_ms` do not count for the evening.
- **macOS:** the delay part works. The channel part says "channel load: not read".
- **Test:** 5 generated days. Rows: 1 slow day, 2 slow days, 5 slow days, 5 days with own speed tests (the present blind M6).

### S12. An old session, read by a new version

A Linux session of version 1.0. It has no signal set, no `host_ms`, no radio notices, no watchdog.

> *(the same headline and findings as the old version gave, except the corrected rules of S1, S4 and S11)*
> This session is from an older version. It has no values for: delay of this computer, stop of the adapter, radio notices. *(S1 of the measurer list)*

- **The danger:** "no signal set" means "a full Linux host". A signal that is added later would read as "given, and nothing happened". Rule: **the meaning of "no set" stops at the signals that
  existed when the set was defined (0626).** Each later signal needs a reading, or a stored "source open" (X8).
- **The line** comes only in the part about this device. It never comes first, and it lowers no trust.
- **A session that continues** over an update has both parts. An outage before the update is judged without the new signals.
- **Test:** `frozen-v0.13.0` and `upgrade-v0.13.0` with the file of exact sentences.

### S13. A healthy week

Linux, cable and Wi-Fi, valid calibration. Nothing happened. **The complete text is four lines:**

> All monitored paths are healthy with no drops recorded. *(exists)*
> *(one line for each path: availability, delay, signal)* *(exists)*
> This computer measured in time. No problem of this computer was seen. *(S1 of the measurer list)*

- **Not in the report:** "3 signals not read", "0 seen; the driver may not count", "Usual here: …", battery, EEE, the antenna test that found nothing, a pair test that was never done.
  They go into the JSON and the table "This device". A doubt gets a line only when it touches a conclusion of this report.
- **A Mac in a healthy week:** "No outages. If one comes, linkwatch may not find its reason: this computer does not report the state of its network adapter and the channel load." *(0629)*
  The daily message says "linkwatch works. Some checks are not possible on this computer." and not "Canary health unknown." each day *(0631)*. The stored state stays `unknown`.
- **One device, Wi-Fi only:** "Monitoring a single path cleanly (connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults)." *(exists)*
- **Test:** the file of exact sentences has a maximum number of lines. A new feature that adds a line to this fixture must explain it.

### S14. Everything in one second

Linux, Wi-Fi only. In a busy time (24 %, usual 0.1 %) the connection stops for 12 s. In these seconds: many repeats, a low rate, "no beacon", a timeout, a restart of the connection that looks
like a soft reset, and then a scan of the system.

> 1 outage(s) came while the Wi-Fi channel was much busier than usual (24% instead of 0.1%). This is the likely reason. The report does not judge the router or the line in this time. *(0655)*

- **Without rule 3 of section 1:** the timeout reads as "The access point disconnected this device", confidence high, and it removes the blind. So the case with the most
  evidence gives the strongest false answer. This is the defect that tasks 0636 (point 4) and 0656 correct.
- **The incident table** shows at most three lines: the reason, the strongest symptom ("The access point did not answer in time"), and one line for all others.
- **Test:** take the lines away one by one. The answer stays the same with each symptom removed. This is a property test: *adding a condition or a symptom never raises the blame or the confidence of `network`.*

### S15. The access point ends the connection

Linux, cable and Wi-Fi. The access point sends "too many devices" and removes this host for 20 s. The channel is calm, the signal is good, the cable is good.

> Ethernet stayed stable while Wi-Fi failed — issue is on the wireless hop. *(exists)*
> The access point ended the connection: it has too many devices. *(0600 step 3)*

- **An act, confidence high.** Failed frames before it are symptoms and give one line at most.
- **Two reasons are not proof** of an act in a full channel or with a weak signal: 4 (this device was silent) and 34 (missing acknowledgements). The access point says there only that it did not hear us.
- **Test:** reason 5 calm; reason 34 calm (act); reason 34 with a busy time (symptom, S1 sentence).

### S16. Slow, but not down

Linux laptop, Wi-Fi only. A download is slow. The delay to the router rises from 5 to 180 ms in the download. In 2 % of the other time this computer added 45 of 60 ms itself.

> During a download the delay to the router itself rises from 5 to 180 ms. The narrow part is the Wi-Fi, not the internet line. *(0635)*
> In 2% of the time this computer was late: it added 45 ms or more to the measured delay. *(0644)*

- **Now:** "latency under load (bufferbloat)" and the advice to turn on queue management in the router. In this case it does not help.
- **`host_ms` never explains an outage.** A slow tick is no outage in the code (`classify.rs`, `is_bad`), so a suspect `HostDelay` could never act.
  Its place is the stalls, the degraded time and the delay lines: ticks that this computer made slow leave these three (0644).
- **Packets out of order (0642, 0646)** change nothing here: the person cannot use "40 of 1000". The value is collected, the text waits (section 8).
- **Test:** a speed test with a rise at the router; row two: the rise only behind the router gives the advice of today; row three: `host_ms` 45 of 60 gives no degraded time.

## 4. The map: signal, fact, conclusion, sentence

Paths are below `crates/lw-core/src/`. One owner for each conclusion. A task that needs another conclusion calls the owner.

| Signal | Fact (kind) | Conclusion and its one owner | Sentence |
|---|---|---|---|
| probes of router, hop, internet | path state; router answered (witness) | layer: `classify/cross_path.rs`, `classify::one_path_verdict` | headline: `verdict/mod.rs` |
| second path | failed too, or good (witness) | `analyze/stages/cross_path.rs` | S4, S6 |
| second device | failed too, or good (witness) | `compare/cluster.rs`, `compare/kind.rs` (0630) | S8, S9 |
| survey | usual level, busy time (condition) | `analyze/busy.rs`; blind and cause: `attribution/busy.rs` (0636) | S1, S2, S14 |
| signal | weak (condition) | limit: `limits::is_weak_signal`; blind: `attribution/blinding.rs` | S7 |
| antennas | one weak antenna (condition of the device) | quality list, step S2 | S8 |
| disconnect with a reason | act, or symptom by its class | `attribution/network.rs` (0656, 0600 step 3) | S14, S15 |
| timeout, no beacon, no acknowledgement, retries, rate | symptom | `attribution/network.rs`: lines only (0656, 0649, 0600 step 3) | one line in the row |
| kernel log, index, crash dump, watchdog | the adapter failed (act) | one family: `attribution/candidates.rs` (0659) | S3 |
| connected time, counters go back | restart of the connection (symptom, weak suspect) | `stages/soft_reset.rs` (0600 step 1) | S3, S14 |
| scan of another program | own scan or a result (condition) | `attribution/scan_order.rs` (0600 step 1) | row of the incident |
| late tick | late host (condition) | `attribution/candidates.rs`; trust: `stages/observer.rs` | S2 |
| `host_ms` | delay in this computer (condition) | new `stages/host_delay.rs` (0644): stalls, degraded time, trust | S16 |
| own bytes and packets, queue | own load (condition); queue = its witness | `ingest.rs`, `candidates.rs`; air: `busy/own_load.rs` | S2 |
| power, battery | change of power (condition) | `candidates.rs` (0600 step 2) | S7 |
| VPN state | programs use a VPN | a limit line, no blind (0600 step 2) | S10 |
| carrier, damaged frames, link speed | the cable side (act of an unknown end) | `attribution/network.rs` (0656, 0221) | S4, S6 |
| router log, uptime, public address | the router or the provider acted (act) | `attribution/network.rs` (0600 step 4) | S5 |
| path MTU | large packets get lost | new `analyze/path_mtu.rs` (0645); first sentence: `verdict` | S10 |
| delay by hour and segment | the evening repeats | new `stages/congestion.rs` (0227); days: 0637 | S11 |
| delay in a speed test | place of the queue | new `analyze/queue_place.rs` (0635) | S16 |
| signal set | given, missing, not known | M18: `attribution/blinding.rs`, `stages/masking.rs` (0629) | S9, S12, S13 |

**One value, one definition:**

| Value | Definition | Who must change |
|---|---|---|
| usual busy level | `usual_busy_levels` (0636): each frequency, all kept data, 30 minutes or more | `measurer-quality.md` 5.2 points to this function for the busy share |
| busier than normal | 20 % (`BUSY_ANOMALY_FLOOR_PCT`) | the pair test and `calibrate` use this constant |
| full channel | 70 % (`BUSY_CONGESTED_PCT`), all readings | the advisor has 60 % (ANALYSIS-MAP, D2): not in this work |
| own load | on the air: 1 Mbit/s (`busy/limits.rs`). As the reason of an outage: 10 Mbit/s or 2000 packets/s | two questions, two values; the names must say which |
| weak antenna | 15 dB, half of 6 h (S2) | 0600 step 3 drops 10 dB |
| one outage | the incident. A pattern counts the episodes of one path, and its sentence names the path | nobody |
| it repeats | 3 local days (`EVENING_SPEED_MIN_DAYS` is the first user) | 0637 makes it common; 0227 has 2 |
| evening, and the rest | 18 to 24 h, and all other hours | 0227 has 02 to 07 h as "quiet": use the rest |
| late host | a tick over 1.5 periods; `host_ms` only for ticks on time | 0644 |

## 5. The order of the evidence for one outage

"Code" compares with master and the finished branches: **=** the same, **≠** must change.

| Step | Question | Rule | Code |
|---|---|---|---|
| 1 | Was it measured? | A gap, an unread link or a sleeping host is "not known". | = (0628 for the unread link) |
| 2 | Did the router answer in the bad ticks? | Then the radio carried it. No radio condition blinds, and none is a cause. | blind =; cause ≠ at the fixed 70 % and for a weak signal (0656) |
| 3 | Did a party act? | Router and provider first, then the access point or the cable, then this computer. The act of the router beats each suspect in the host. | = ; the timeout is no act ≠ (0656) |
| 4 | Did this computer act or suffer? | The adapter family first, then sleep and clock, then own load and late ticks, then the weak ones. Each has a maximum length. The longest one counts, never the sum. | = ; the watchdog window is new (0659) |
| 5 | Did another path or device fail too? | Then a fault of one path is not the reason. It is a line, and the advice names the common part. | suspects =; carrier advice ≠ (0656); two devices ≠ (0630) |
| 6 | Was the air full, or the signal weak? | Blind the router and the line, whoever filled the air. Name it as the cause only when others filled it. | 0636, with the accepted change |
| 7 | Is a signal missing that could explain it? | "Cannot judge" for the length that this fault can have (M18). | 0629 |
| 8 | Nothing of this? | `network`. `low` with one path, `medium` with a good second path. | = |

Step 4 comes before step 6: an outage that the host covers is not blinded (`blinding.rs` returns first). Step 6 also removes the blame from "network and host".
The incident takes the cause of its longest network episode (`stages/incidents.rs`). Two paths can so show two causes in the table, but the headline has one.

**All pairs that can explain the same second:**

| Pair | One event? | Who decides | State |
|---|---|---|---|
| busy channel / retries, low rate, no acknowledgement | yes | the channel; the rest are lines | 0600 step 3 must follow |
| busy channel / timeout, no beacon | often | the channel blinds; the timeout is a line | **X1** |
| busy channel / own load | can be | full = blind; cause only for others | accepted, 0636 |
| busy channel / scan after the loss | no: the scan is a result | the busy time goes on through it | added to 0636 |
| busy channel / late host | no | the host, when it covers the outage; else the blind | = |
| busy channel / weak signal | no | one blind, the channel first; `f_busy_raised_signal` says that both changed | 0636 |
| weak signal / weak antenna | yes | the signal is judged; the antenna explains it and names the device | S2, S6 |
| soft reset / crash dump / watchdog | yes | the strongest; one line | **X2** |
| adapter reset / late position in the outage | yes | the watchdog count moves the start back | **X2** |
| adapter reset / carrier loss of the same adapter | yes, for a USB cable adapter | the adapter: the link went because the interface went | **X3** |
| adapter sign / disconnect or roam | often | the disconnect explains the soft sign, not the strong one | 0600 step 1 |
| adapter sign / router answered | no | a hard sign can still be true, but not for these ticks: the adapter carried answers | soft: 0600 step 1; hard: 0659 |
| scan / disconnect | the scan is often the result | the order in time (1.5 ticks) | 0600 step 1 |
| late tick / `host_ms` | yes | the late tick; `host_ms` counts ticks on time only | **X4** |
| `host_ms` / router delay | the first is a part of the second | subtract, never add | 0644 |
| queue / own traffic | yes | own traffic; the queue is its witness | 0651, later reader |
| own speed test / delay under load | yes | the load incident; no outage of the network | = |
| change to battery / power save / late tick | often | power save and late tick have own signs; the change is only a line then | **X7** |
| damaged frames / carrier loss | yes | carrier loss | in the spec of 0221 |
| damaged frames / watchdog of the card | often | the card of this computer | 0659, then 0221 |
| carrier loss / other path failed | yes: the router went down | the common part | **X5** |
| new public address / line down | yes | one act of the provider; the address is its line | 0600 step 4 |
| new public address / new network of the laptop | yes | the network change; no cause | in the spec of 0225 |
| VPN / line down | no | the line: probes run below the VPN | **X6** |
| large packets lost / VPN | can be | the finding; its place is "behind the router" | 0645 |
| evening delay / busy channel in the evening | yes for the Wi-Fi part | 0636 names the time, 0227 only the number of days | **X10** |
| missing signal / busy channel | no | the first blind that fits; one line | 0629 |
| missing watchdog / given `driver_reset` | one family | missing only when the whole family is missing | **X8** |
| VPN, path MTU, evening / any outage | no | they are findings about time without outage; they never change an incident | = |

## 6. Conflicts, double rules and gaps

Severity: **A** = a false answer, **B** = a true but useless or double sentence, **C** = a wrong owner or order.

| # | Sev. | Conflict | Decision | Task |
|---|---|---|---|---|
| X1 | A | A timeout is evidence against the access point: high confidence, it removes the blind and contradicts host suspects. The new notices of 0649 would do the same | A timeout, "no beacon" and "no acknowledgement" are symptoms. Reasons 4 and 34 are symptoms in a full channel or with a weak signal | 0656; before 0600 step 3 |
| X2 | A | An adapter that stops is reported 5 s or more later, and reads as a consequence. Four signs of one fault have four rules | One family with one line. The watchdog has a window backwards | 0650, 0659 |
| X3 | A | A cable adapter that goes away makes its own carrier loss in the same tick. This "cable side" contradicts the reset | A carrier loss in the same tick as "interface gone" is a part of the reset. Small: a cable without link is no outage, so only the first ticks count | 0659 |
| X4 | C | The suspect `HostDelay` can never act, and late ticks would count two times | No suspect. Stalls, degraded time, delay lines; ticks on time only | 0644 |
| X5 | B | Advice "check the cable" when the Wi-Fi failed too; a radio condition as the cause of a fault behind the router | Lines, not causes | 0656 |
| X6 | A | M7 would say that the provider cannot be judged with a VPN | No blind, no trust reason, no change of the support pack. One limit line. Reason: probes are bound to the interface | 0600 step 2 |
| X7 | B | `t_on_battery` lowers trust for a healthy laptop. Power save, late ticks and heat have own reasons already | Drop `t_on_battery`. Keep the suspect with 15 s and one line | 0600 step 2 |
| X8 | A | An old Linux session reads as "given and quiet" for a new signal; a driver without the source gives nothing or 0 | The meaning of "no set" stops at 0626. A new event source stores "source open", a new counter stores its first reading. M18 asks for the family, not for each member | 0649, 0650, 0659 |
| X9 | A | `compare` joins only network incidents. Two devices that fail in one busy channel give "nothing" or "the place" | Each inconclusive incident can join; none can start a network fault. Only inconclusive ones: the own text of S9. This changes Linux results too | 0630, after D4 |
| X10 | B | `f_evening_rtt` has no days; 0227 would be a second finding and says "neighbours" | 0637 adds the days, 0227 replaces the finding | 0637, 0227 |
| X11 | B | The headline does not name the busy channel, the weak signal, the missing signal or this computer | New codes with one rule: the reason of more than half of the incidents of that group. Else the sentence of today | 0655, 0658 |
| X12 | B | One busy time gives up to six lines: two blinds, cause, note, finding, median finding | One line in a row; the finding once; the note `c_busy` only without a cause | 0655 |
| X13 | A | After a move the usual level is from the old room | A busy time of more than 24 h is the new usual | follow-up of 0636 |
| X14 | A | A side-by-side test stays valid after an antenna fails | The antenna test must have the same result at both times | S6 |
| X15 | C | Linux without channel load says `network`, `low`; a Mac says "cannot judge" for the same facts | Owner decision D1 | 0655 |
| X16 | C | Own traffic "not read" could become 0 and then "little traffic of this computer" | Not read = the blind can stay, no cause, no such words | 0636, 0628 (accepted) |
| X17 | B | The patterns count only outages of the network. After 0636 the outages of a busy channel leave them, so a channel that is busy each evening has no sentence | 0227 says on how many days the busy time came. The patterns stay as they are | 0227 |
| X18 | C | The steps S1 to S6 of `measurer-quality.md` had no task files, and S2, S6 are in two scenarios | Created: 0660 to 0666 (0662, step S3, is built); S1 first | 0660 to 0666 |

## 7. The order of the work

**Common files that make tasks serial.** `locale_en.ts`, `locale_uk.ts`, `dist` and `CHANGELOG.md` are in each task with a text. So "parallel" means: no common Rust file. The
second branch rebuilds `dist` after the rebase.

| Lane | Files | Order in the lane |
|---|---|---|
| **L1 attribution** | `analyze/attribution/**`, `analyze/stages/{facts,observer,soft_reset}.rs`, `analyze/busy/**` | 0636 and 0600 step 1 (one, then the other) → 0656 → 0659 → 0600 steps 3, 2, 4 → 0644 → 0629 |
| **L2 headline** | `verdict/**` | 0655 → 0658 → 0645 → 0227 (the last two: one new sentence each) |
| **L3 collection** | `lw-model/src/model.rs`, `lw-run/src/tick.rs`, then own files | 0628 → 0641 → group of four: 0642, 0643, 0649, 0650 → 0651 |
| **L4 comparison** | `compare/**`, `home_network.rs` | 0648 → 0630 → 0652 → S6 |
| **L5 patterns** | `analyze/detect.rs`, `pack_rules/asks.rs` | 0637 → 0635 → 0227 |
| **L6 this device** | new `quality/**`, `lw-check/src/calibrate.rs` | S1 → S2 → S3 → S4 → S5 |

| Wave | Runs at the same time | Then stop and measure |
|---|---|---|
| 1 | 0636, 0600 step 1 (merge one by one); 0628; 0648 | – |
| 2 | 0656 (L1); 0655 (L2); 0641 (L3); 0637 (L5); 0657 (tests only) | **M1:** all golden files and private sessions, before and after. Count for each answer: `network` must not grow; each changed row has a reason. Read the first sentences as a person |
| 3 | 0659 waits for 0650. In parallel: 0642, 0643, 0649, 0650 (L3); 0658 (L2); 0630 (L4); S1 (L6); 0635 (L5) | **M2:** 7 days with `host_ms` on the lab host. No `t_host_delay` on a day without late ticks, else no 0644. **M3:** radio notices from two drivers (test LT1), else 0600 step 3 uses only the data that exist |
| 4 | 0659, then 0600 step 3 (L1); 0645 (L2), then 0227 (L5, L2); S2 (L6); 0652 (L4) | **M4:** the bad-cable check E7 of 0221. No growth of the error count on common cards = the CRC rule stops |
| 5 | 0600 steps 2 and 4, 0644 (L1); S3 to S5 (L6) | **M5:** one real side-by-side pair before S6 fixes its limits |
| 6 | 0629, 0631, 0632, then the Mac and Windows observers; S6 | MT1 before the first Mac session |

- **0600 step 3 before step 2:** step 3 uses the rule of 0656 at once. Step 2 has one small suspect and one line left.
- **0655 needs only the type of the blind and its numbers from 0636.** It can start when 0636 is merged.
- **0629 late:** no Mac session exists before 0632 and 0407. Exception: when the owner starts 0407 earlier.
- S1 changes `ingest.rs` and `markdown.rs`. Do not run it beside a task of L1 that changes `ingest.rs` (0600, 0644).

**The end-to-end test (0657).** One generator makes the sessions of section 3 from a short table: ticks, survey, events. It uses only documentation addresses. Each folder has `expect.json`, `snapshot.json` and
`person.txt`: the headline, the findings, and the lines of the incident rows, in English and Ukrainian. The test compares exact text. S8, S9 use two folders and the result of `compare`.
A scenario of a feature that does not exist yet has its row in the task, not a red test on master. Each task adds the scenario that it completes.

## 8. What to stop, merge or delay

Owner 2026-12-22: accepted, with one change. **Collection is never delayed because no sentence reads it yet.** So 0651, 0653 and step E3 of 0221 are collected now; only their readers wait.

| Item | Proposal | Reason: which sentence changes? |
|---|---|---|
| 0653 (second signal value, USB power, pause frames); dropped: now 0685 (L4, built) and 0686 (L5, L6) | **not now** | none in S1 to S16 |
| 0221 steps E2 to E6 | **wait for E7**; then link speed first | S6 has the correct headline already; many cards may not count errors |
| `n_eee_active`, cable test (E8) | **not now** | none; the first needs three short losses each night, the second most cards cannot do |
| 0646 (packets out of order in the text) | **not now**; 0642 still collects | a person cannot use the number; no limit exists before 20 tests on 2 hosts |
| `HostDelay` as a suspect | **remove** | it can never act (X4) |
| `t_on_battery`, `t_vpn`, blind M7 | **remove** | two are noise, one is false (X6, X7) |
| `f_cgnat` | **not now** | none about an outage or a slow time |
| cause `rate_collapse` | **merge** into the symptom line | S14, S15: the condition or the act decides |
| `f_evening_rtt` | **merge** into 0227 | S11 |
| "Usual here: …" as a line | **merge** into the table "This device" | S13 must stay short |
| 0651 (queues) | **after M2** | S2 only, and only with a later reader |
| 0559 (monitor mode) | trial only, as decided; the task is dropped now | S1: the one sentence that nothing else can give |
| S5, S6 (side by side) | **last** of L6 | S8 only, and only in homes with two devices |
| 0652 | only the values that `compare` reads today | the others need no code before a second platform exists |
| 0230, 0231, 0232, 0233, 0234 | not part of this plan | they add other faults, not another reason for the same second; 0232 waits for the owner. The rule of section 5 holds for them too |
| 0708 to 0716 (load test between two own devices, [load-and-pair-tests.md](load-and-pair-tests.md)) | not part of this plan | after the collectors and the spec 0577. The window of the load is an act of the observer: it can only take blame from the network |
| 0717 to 0727 (one console, several meters, [console-and-meters.md](console-and-meters.md), accepted 2026-12-23) | not part of this plan | they add no signal and no verdict. The notice of a test between two other devices has the same rule |

## 9. New Ukrainian texts

English is in the scenario. The task writes both; a change of the meaning needs a change here. Names of codes are proposals.

| Code (task) | Ukrainian |
|---|---|
| `inconclusive_busy` (0655) | Збоїв: {n}. Вони сталися, коли канал Wi-Fi був значно зайнятіший, ніж зазвичай ({busy}% замість {usual}%). Це ймовірна причина. Роутер і лінію за цей час звіт не оцінює. |
| `inconclusive_full` (0655) | Збоїв: {n}. Вони сталися, коли канал Wi-Fi був переповнений (зайнятий на {busy}%). Частину навантаження міг створити цей комп'ютер. Звіт не може сказати, що відмовило: Wi-Fi, роутер чи лінія. |
| `inconclusive_weak` (0655) | Збоїв: {n}. Вони сталися, коли сигнал Wi-Fi був слабкий ({dbm} дБм). Поставте пристрій ближче до роутера або підключіть кабель. Роутер і лінію за цей час звіт не оцінює. |
| `inconclusive_signal` (0655, 0629) | Збоїв без визначеної причини: {n}. Цей комп'ютер не повідомляє: {signals}. Причину показав би кабель або другий пристрій. |
| `wifi_busy` (0655) | Кабель працював, а Wi-Fi ні. У цей час канал Wi-Fi був значно зайнятіший, ніж зазвичай ({busy}% замість {usual}%). |
| `all_ok_host`, `single_host` (0658) | Мережа працювала добре. Збоїв через цей комп'ютер: {n}. Причина: {reason}. (Слабка підозра: «Ймовірна причина».) |
| `f_host_incidents` (0658) | Ще збоїв через сам комп'ютер: {n}. Причина: {reason}. (Так само.) |
| its reasons (0658) | зупинився мережевий адаптер / комп'ютер не встигав вимірювати / інша програма шукала мережі Wi-Fi / комп'ютер сам передавав багато даних / комп'ютер перейшов на батарею |
| `a_adapter_stopped` (0659) | На початку збою мережевий адаптер цього комп'ютера перестав передавати дані. Про це повідомив його драйвер. |
| `a_assoc_timeout` (0656) | Точка доступу не відповіла вчасно. Причиною може бути слабкий сигнал, зайнятий канал, цей адаптер або сама точка доступу. |
| `a_carrier_loss_common` (0656) | Кабель втратив з'єднання одночасно з Wi-Fi: вимкнувся роутер, його комутатор або живлення. |
| `a_public_addr` (0600 step 4) | Після цього збою лінія має нову публічну адресу: роутер заново підключався до провайдера. |
| `f_vpn_below` (0600 step 2) | Програми на цьому комп'ютері користувалися VPN {pct}% часу. linkwatch вимірював з'єднання під VPN. Збій усередині VPN тут не видно. |
| `large_packets` (0645) | Збоїв не було, але за роутером губляться великі пакети. Деякі сторінки або VPN можуть зависати. |
| `evening_slow` (0227) | Збоїв не було, але ввечері з'єднання було повільним: днів {days} із {total}. |
| `f_evening_congestion`, provider (0227) | Увечері затримка до провайдера зростає з {quiet} до {peak} мс, а до роутера лишається {gw} мс. Повільна частина — лінія або мережа провайдера. |
| `f_evening_congestion`, Wi-Fi (0227) | Увечері канал Wi-Fi зайнятіший, і затримка до самого роутера зростає з {quiet} до {peak} мс. |
| `f_queue_wifi` (0635) | Під час завантаження зростає затримка до самого роутера: з {idle} до {load} мс. Вузьке місце — Wi-Fi, а не інтернет-лінія. |
| `t_host_delay` (0644) | {pct}% часу запізнювався сам комп'ютер: він додавав до виміряної затримки {ms} мс або більше. |
| `cf_local_device` (S6) | {label}: збоїв, коли інший пристрій лишався онлайн: {n}. Причина — місце або сам пристрій. |
| `cf_both_unsure` (0630) | Пристроїв, які втратили з'єднання одночасно: {n}. Отже, це не збій одного пристрою. Канал Wi-Fi був зайнятий: причина в ефірі або в роутері. |
| `dev_ok` (S1) | Цей комп'ютер вимірював вчасно. Проблем із самим комп'ютером не було. |
| `dev_old_session` (S1) | Цей сеанс записала старіша версія. У ньому немає даних про: {signals}. |
| `all_ok_limited` (0629) | Збоїв не було. Якщо збій станеться, linkwatch може не знайти причину: цей комп'ютер не повідомляє: {signals}. |
| canary text (0631) | linkwatch працює. Деякі перевірки на цьому комп'ютері неможливі. |

## 10. The brief's questions

| Question | Answer |
|---|---|
| Can two features give different causes for one outage? | Not after section 5. Today yes: X1, X2, X5. The order of section 5 decides, and the owner is `lw-core/src/analyze/attribution` |
| Can evidence count two times? | Suspects do not add up: the longest one counts. Two sources of one event can still give two lines or two trust reasons: X2, X4, X7, X12 |
| Can more evidence make the result worse? | Today yes: X1, and the own traffic of point 2 in section 1. The property test of S14 keeps it out |
| Does missing evidence stay "not known"? | On a limited platform yes (0629). On Linux no: D1, X8. For own traffic: X16 |
| Does each value have one definition? | After the second table of section 4 |

## 11. Decisions for the owner

| # | Question | Options (recommended first) | Main reason |
|---|---|---|---|
| D1 | A Linux host that cannot read the channel load (built-in Wi-Fi of a Raspberry Pi, many Intel laptops), Wi-Fi only, router silent: what does it say? | **a) Now: the answer of today, `network` with low confidence, and one sentence: "Channel load: not read. A busy channel is not excluded." / "Зайнятість каналу не вимірювалась. Зайнятий канал не виключено."** b) As on a Mac: "cannot judge" | b) removes most answers for these users at once. a) is true and costs one sentence. Look at b) again after M1 |
| D2 | Stop or delay the list of section 8? | **a) Yes.** b) Build all | No scenario gets another sentence from them. The time goes to 0655, 0656, 0659 |
| D3 | From how many days does the report say "it repeats"? | **a) 3 days, for all patterns.** b) 2 days for the evening delay | Two evenings can be chance, and the support pack can send this to the provider |
| D4 | Two devices failed in one second, but each one alone "cannot judge". May `compare` say that it was not one device? | **a) Yes, without a layer: "the air or the router".** b) Say nothing | Two devices are the best witness that exists without a cable |
| D5 | Correct the advice "turn on SQM" now (0635; D4 of `upload-test.md`)? | **a) Yes.** b) With the upload test | The advice can be wrong today (S16). It changes some golden files, each with a reason |

**Recommendation:** accept a) for all five. Build waves 1 and 2, then stop at M1. Main reason: they correct answers that are false or empty today; later sources only add evidence to the same wrong order.

## 12. Not checked

- Nothing was compiled or run. The scenario numbers are invented for the tests. No private session was read for them.
- The time after which a driver reports a stop (5 s is the usual kernel value) is from general knowledge. Task 0650 must read it in the kernel source.
- Task 0647 (the state of a running session) gives no sentence about an outage. It is outside this document.
- That the kernel sends its timeout mark also with a disconnect of a live connection was not checked. X1 is correct in both cases, but its effect today can be small.
- A VPN with a firewall rule against traffic outside the tunnel can stop the probes: an outage that programs do not have. A DNS server inside a VPN is asked below it. Not tested.
- The tasks 0230 to 0234 were read only for overlaps, not analysed.
