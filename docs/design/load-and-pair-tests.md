# A load test between two of your own devices

Status: accepted by the owner, 2026-12-22: option a for D1, D2, D4 and D5. D3 is changed: the console approves (section 7.1), and no test needs a typed code.
Docs only: no code, and nothing here was run. Base: `32efcef7`. The console and the permit: [console-and-meters.md](console-and-meters.md) (draft for the owner).
Tasks: 0708 to 0716 (section 11). No work starts before the owner ends the pause.
Facts from outside carry a mark [L1]..[L16]: the list with links is section 14, all read on 2026-12-22. "Estimate": not a
measurement. "Not checked": nobody looked. Paths without a prefix are below `crates/`.

## 1. Result in short, and the decisions

**With two devices** a person can learn one thing that linkwatch cannot say today: how much the home itself carries, without the
provider. If the Wi-Fi carries 300 Mbit/s and the internet test on the same Wi-Fi gives 90, the Wi-Fi is probably not the limit.

**With one device and the router** no true number is possible: an ordinary router does not count what it received.
The delay to the router under a download is possible, and task 0635 already has it. Two other ideas need a trial first (section 8).

**The first step** is small: one command on the console, one minute, TCP in both directions, one device on a cable and one on
Wi-Fi. The number comes only from the side that received. The first version gives the numbers and the facts of both ends. It
names the slow part only after one real pair was measured.

Each result speaks about *these two devices at this place*. A slow second device gives "at least N", never "the network is slow".

| # | Question for the owner | Options (recommended first) | Reason for the first option |
|---|---|---|---|
| D1 | You decided that two devices do not talk to each other (decision 4 of [measurer-quality.md](measurer-quality.md)). May they talk for this one test? | **a) Yes, for at most 6 minutes, after the yes of a person. Decision 4 stays for `calibrate --pair`.** (Accepted as "after a command on both". D3 then gave the yes to the console, so a test has at most 90 s: 30 s to start and 60 s of load) b) No: then no test between two devices | The number of received bytes exists only on the other device. Without it the sender counts what it put in its own queue |
| D2 | What is in the first version? | **a) TCP in both directions, from the command line.** b) Also the call test of section 6. c) Everything in section 3 | a) shows how much the Wi-Fi carries, to compare with the internet test. Each other part needs a) first |
| D3 | How does the second device agree? | **Owner: the console approves, with the same mechanism that makes a device the console (0577).** The first proposal was a new code for each test | One mechanism for trust, not two. No code for each test, also not as a second way (owner, 2026-12-22). Section 7.1 says how |
| D4 | When is it built? | **a) After the collectors 0642 and 0684, before the web UI. A Mac can be the second device after 0678.** b) First after the pause | Without 0642 and 0684 the test cannot see that a *device* was the limit |
| D5 | May we try the two one-device ideas by hand, one minute each, in your home? | **a) Yes, once, with you present; the numbers decide.** b) No, drop them | One of them would measure the Wi-Fi without a second device. Nobody knows if real adapters permit it |

Main reason for this function: it helps with the question that a person asks before they call the provider: "is it my Wi-Fi?"

## 2. Topologies

| Topology | What it measures | Decision |
|---|---|---|
| **One on a cable, one on Wi-Fi, same router** | The Wi-Fi hop, plus the bridge in the router. Not the provider | **First**, with two conditions: see below |
| Both on a cable, same router | The two devices, the cables and the switch part of the router | **The same command.** Use it as the reference when the first result is low: it shows if the second device can go faster |
| Both on Wi-Fi | Each packet uses the air twice | **Allowed, but no place.** The text says that it cannot tell which Wi-Fi was slow |
| A direct cable between the devices | Two devices and one cable | **Refused.** The path has no router, so the session shows an outage. The reference above gives the same answer |
| One device outside the home | The line | **Refused here.** It needs an open port to the internet. [upload-test.md](upload-test.md) (0232) measures the line with a server |

The two conditions for the first row:
1. **It does not separate the Wi-Fi from the router by itself.** Both devices must ask the router for its delay during the
   test. A rise only at the Wi-Fi end points to the Wi-Fi hop. A rise at both ends does not.
2. **The cable must be proven.** A cable link of 100 Mbit/s is slower than most Wi-Fi. The link speed is read already
   (`lw-sense/src/run_counters/link.rs:38`).

## 3. The tests

| Idea | What a person learns | Decision |
|---|---|---|
| **TCP, each direction** | How much the home carries | **Steps 1 to 4** |
| **Delay to the router under this load** | How late a click or a call becomes when the Wi-Fi is full | **Step 2**, in the same minute, no extra test |
| **Repeated packets per direction** | The sender's kernel counts what it sent again [L1]. Each end is the sender once, so both directions have the count | **Step 2**, free. "Repeated", not "lost": a late packet is repeated too |
| **Call test**: small UDP packets both ways, idle and under load | Loss and uneven arrival per direction. TCP hides both | **Step 8**, small, later (section 6) |
| UDP at full speed | The same number as TCP | **Refused.** UDP needs its own rate control [L2]. TCP has one |
| Load in steps until loss or delay appears | The point where the queue starts. RFC 9097 has such a search [L3] | **Refused.** TCP finds the full rate, and the delay is measured there. A person cannot use the steps |
| Many small packets, to load the CPU of the router | – | **Refused.** Traffic between two home devices does not use the part of the router that serves the internet (estimate: often a switch chip). The result would not hold for the internet |
| Long run (10 minutes and more) | Heat, adapter resets, a bad cable | **Refused for now.** It fills the home for minutes. The driver and cable readers see such a fault under normal load. Open it again when a real device fails only in a long run |
| Path MTU between the devices | – | **Refused.** Task 0643 tests the path that matters, to the internet |
| Faults on purpose | – | **Not in the product**: [FAULT-LAB.md](../FAULT-LAB.md) (section 10) |

RFC 2544 tests "MUST NOT be used on production networks" [L4]. A home in use is one. So this test uses normal TCP with its
rate control, a short time, and a person who agreed. It makes no RFC 2544 claim. RFC 6349 uses the same three values as we do: the TCP rate, repeated bytes, and
the delay in the transfer against the idle delay [L5].

## 4. What a person does and reads

### 4.1 The commands

One time, before the first test: add the second device to the console ([console-and-meters.md](console-and-meters.md) §4.1). Then, for each test:

1. On the console: `sudo linkwatch load-test kitchen`. It tests between this device and the meter "kitchen". Nobody does anything at the other device.
2. It shows the question below and starts after "y".
3. After about 45 seconds the console shows the result. The sessions of both devices have it too.

Other forms: `load-test kitchen attic` tests between two other meters. `kitchen:wifi` or `kitchen:cable` names a path, `--this wifi` the path of this device. A device with two
paths and no name: the command asks. Ctrl-C at the console stops the test within 2 s. `sudo linkwatch load-test stop` does the same on **any** of the two devices.
"this device" in the texts is the first one of the two, and with two other meters the texts have their names.

| Text | English | Ukrainian |
|---|---|---|
| Question, at the console | This test fills your home network for about 45 seconds. Calls and video in your home can stop. It uses no internet traffic. | Цей тест приблизно на 45 секунд повністю займе вашу домашню мережу. Дзвінки й відео вдома можуть перерватися. Інтернет-трафік не витрачається. |
| Result | Between these two devices: {d} Mbit/s to this device, {u} Mbit/s from it. | Між цими двома пристроями: {d} Мбіт/с до цього пристрою, {u} Мбіт/с від нього. |
| Delay | During the test the router answered this device in {b} ms. Before the test it was {a} ms. | Під час тесту роутер відповідав цьому пристрою за {b} мс, а до тесту за {a} мс. |
| This device was the limit | At least {n} Mbit/s. This device could not go faster, so the network can be faster. | Щонайменше {n} Мбіт/с. Швидше не зміг сам цей пристрій, тож мережа може бути швидшою. |
| Other device was the limit | At least {n} Mbit/s. The other device could not go faster, so the network can be faster. | Щонайменше {n} Мбіт/с. Швидше не зміг інший пристрій, тож мережа може бути швидшою. |
| Cable | The cable was the limit: it is connected at {l} Mbit/s. | Обмеженням був кабель: він підключений на швидкості {l} Мбіт/с. |
| Wi-Fi | The Wi-Fi was the slowest part between these devices. This is normal: a cable is usually faster. | Найповільнішим між цими пристроями був Wi-Fi. Це нормально: кабель зазвичай швидший. |
| Router or Wi-Fi | The router answered later to both devices. We cannot tell if the router or the Wi-Fi was slow. | Роутер довше відповідав обом пристроям. Не можна сказати, що було повільним: роутер чи Wi-Fi. |
| Both on Wi-Fi | Both devices use Wi-Fi, so we cannot tell which connection was slow. Connect one device with a cable and repeat. | Обидва пристрої на Wi-Fi, тож не можна сказати, чиє з'єднання повільне. Підключіть один пристрій кабелем і повторіть. |
| Cannot tell (the second sentence only when a value was not read) | We cannot tell which part was slow. Not read: {what}. | Не можна сказати, що було повільним. Не вдалося прочитати: {what}. |
| Against the internet test | Your Wi-Fi carried {n} Mbit/s here. The internet test gave {m}. So the Wi-Fi was probably not the limit of the internet test. | Ваш Wi-Fi передав тут {n} Мбіт/с. Тест інтернету показав {m}. Отже, швидкість інтернету, найімовірніше, обмежував не Wi-Fi. |
| Not measured | Not measured: the other device did not answer. A firewall or a guest network can block it. This says nothing about your internet. | Не виміряно: інший пристрій не відповів. Його може блокувати фаєрвол або гостьова мережа. Про ваш інтернет це нічого не каже. |
| Stopped | Stopped after {s} seconds. Not measured. | Зупинено через {s} с. Не виміряно. |
| Refused | Not started: {reason}. | Тест не розпочато: {reason}. |

### 4.2 The minute

| Second | Step | Reason |
|---|---|---|
| 0–1 | Each device sends to itself through its own loopback | Shows what the program can do on this device, on each system. An upper limit only: the adapter and its driver take no part |
| 1–11 | Nothing is sent. Both ask the router 5 times per second, as `calibrate` does (`lw-check/src/calibrate.rs`) | The idle delay |
| 11–26 | To the first device. The first 2 s do not count | TCP starts slowly; 2 s as in upload-test.md §5.2 |
| 26–29 | Pause | The queue empties |
| 29–44 | From the first device | The other direction |

One TCP connection carries the data (RFC 6349 permits one or many [L5]). The first device opens **all** connections, also for the
direction to itself. So only one device needs an open port. The console tries one device as the receiver, and changes the roles one time when the port is blocked.

At 1 Gbit/s this is about 3.8 GB inside the home (calculated) and nothing on the line of the provider.

## 5. Which part was slow

### 5.1 The evidence

| Part | Evidence that it was the limit | Evidence that it was not |
|---|---|---|
| This or the other device | Busiest core ≥ 90 %; a late timer (99 % of the waits, above 5 ms, as `calibrate`); the receiver's window was closed for more than 10 % of the send time (`tcpi_rwnd_limited` of `tcpi_busy_time` [L1]); the loopback number is below 2 × the result | None is true, and these were read at each end: the timer, the loopback number, and the core **or** the window |
| The cable | The result is ≥ 85 % of the link speed | The link speed was read and the result is below |
| The router | No proof exists. The delay to the router rises at **both** ends: it is possible | The delay at the cable end did not rise |
| The Wi-Fi hop, with the radio of the router | It is left when the three parts above are excluded, and the delay rises at the Wi-Fi end | The delay does not rise at the Wi-Fi end |
| The provider | Not in this test | Always: no packet leaves the home. A test through a tunnel or another network is refused |

All limits are estimates until task 0713 measured one real pair. The highest possible TCP rate on Ethernet is 94 % of the
link speed (calculated: 1448 of 1538 bytes), so 85 % leaves room for small errors. "Rises" means at least 5 ms **and** at least
twice the idle delay. This is not the 100 ms of `f_bufferbloat` (`lw-core/src/analyze/limits.rs:175`): that limit is for an
internet delay that a person feels, this one only finds the place of a queue.

### 5.2 The table (the first row that matches decides, for each direction)

| # | State | Text of 4.1 |
|---|---|---|
| 1 | No connection | Not measured. (A refused permit: Refused, with the reason) |
| 2 | The test stopped, or fewer than 5 s count | Stopped |
| 3 | The receiver sent no byte count | Not measured. **No receiver count, no speed**, the rule of upload-test.md |
| 4 | A device was at its limit | This / other device was the limit |
| 5 | The result is ≥ 85 % of the link speed of a cable | Cable |
| 6 | Both devices on Wi-Fi | Both on Wi-Fi |
| 7 | A value that 5.1 needs to exclude a device or the cable was not read, or a delay series has fewer than 20 answers | Cannot tell |
| 8 | One end on Wi-Fi, both ends show a rise | Router or Wi-Fi |
| 9 | One end on Wi-Fi, only that end shows a rise | Wi-Fi |
| 10 | Other | Cannot tell |

Rules around the table:
- **The Wi-Fi as the slowest part is no fault.** The row gives no advice, no finding and no count of incidents.
- **The comparison with the internet test** appears only when all of this is true: same Wi-Fi path, same access point, less than 1 hour apart, the direction to
  this device, any of the rows 4 to 10, internet test without error, and a home result ≥ 2 × the internet result (estimate: Wi-Fi changes in an hour). "At least N" is
  enough for it. It never names the provider: the test server can also be slow.
- **A busy channel** (≥ 20 % before the test, `BUSY_ANOMALY_FLOOR_PCT`) adds one line: "The channel was busy before the test. Repeat it later."
- **Never "good".** A value that was not read is named. It never counts as "not the limit".
- **A known weak point**: a router with a good queue for its Wi-Fi shows no rise. Then row 10 says "cannot tell". 0713 shows how often.
- One test is one sample. The text has no word such as "always".

**The router can answer a ping late and still forward well**: a full CPU puts its own answers last. RFC 1812 demands an echo
server, but gives no speed [L6]. Linux does not limit echo answers by default (`icmp_ratemask` 6168 has no bit 0 [L7]); other systems
were not checked. So a rise at the router is a hint for the place, not proof of a slow router. Row 8 says "cannot tell".

## 6. The call test (step 8, later)

100 packets of 200 bytes per second in each direction, for 30 s idle and in both loaded parts. This is about 0.2 Mbit/s: it loads nothing.
Each packet has a number and the send time of its own device.

- **Loss per direction**: the receiver counts the missing numbers. 3000 packets show a loss of 0.1 % as 3 packets.
- **Uneven arrival per direction**: the difference in spacing, sent against received (RFC 3550, section 6.4.1 [L8]). It needs no common clock.
- **Extra delay per direction**: transit time minus the smallest one of the run. A drift of 50 ppm gives 1.5 ms in 30 s (calculated; the 50 ppm is an estimate).
- **Not possible**: the true one-way delay. It needs clocks that agree better than NTP gives in a home [L9]. The text never shows such a number.
- STAMP (RFC 8762) is a standard for this [L10]. We take its idea: the receiver keeps its own count, so loss has a direction. We do not take its packet format: nobody else talks to it.

"In a call, {x} % of the packets would be lost on the way to this device and {y} % on the way from it, while the Wi-Fi is full." /
"Під час дзвінка, коли Wi-Fi повністю зайнятий, губилося б {x} % пакетів до цього пристрою і {y} % від нього."
A packet that our own socket dropped is no network loss: the socket counter of task 0683 (V17) is subtracted, and shown.

## 7. Safety

| Risk | Rule |
|---|---|
| A test without a person | Only a person at the console starts a test. No timer and no config key |
| The other side did not agree | Its owner agreed one time, when they added it to the console, and gave the right "start a load test". Each test needs a permit with one use (section 7.1). A device that is not paired cannot take part |
| **A load tool against others** | The address must be a private IPv4 address in the subnet of the chosen interface, not the gateway, not our own, not behind a tunnel. A name is refused: only an address. There is no option to go around this |
| The receiver sends to a third party | It sends only on a TCP connection that proved the permit. For UDP: only to the address of that connection, after it returned a random value (address check, as QUIC does [L11]) |
| An open port | Open only on the one address of the chosen interface, for at most 30 s after the permit came. It reads only from the address in the permit, takes one test, then closes the port. 10 wrong proofs close it too |
| Too long, too much | 60 s for the whole test and 5 GB per direction. Each end has its own clock and its own limit. Known limit: above about 5 Gbit/s the bytes end the test too early, so it gives no result |
| Lost control | Each end sends a sign of life every 0.5 s. 2 s without one: both ends stop. RFC 9097 demands the same idea [L3] |
| Guest or foreign network | A Wi-Fi without a password: refused, by the reading of E3 in [home-mode.md](home-mode.md). Security not read: the question says so, the person decides. The path must be on the session network (`lw-run/src/target_watch.rs:62`). A guest network that isolates its clients gives "Not measured" |
| Metered line | No block: the traffic stays in the home. A phone hotspot counts the same: the two devices talk through the phone, not through its line (estimate) |
| A live call in the home | linkwatch cannot see it. The question names it. Own traffic above 1 Mbit/s (mean of 5 s) on either device: refused |
| Open outage, or 60 s after it | Refused. A test would destroy the evidence |
| Another speed test, scan or `calibrate` on either device | Refused, with the reason |
| Someone listens on the LAN | They see that a test runs and between which addresses. The secret of the permit never crosses the network readable, so they cannot start or join a test. The data are random bytes |
| A stolen console | At most 6 tests in one hour, each with all limits of this table. Only from inside the home. The limit is in each meter |

### 7.1 Who approves: the console (owner, 2026-12-22)

One program has two roles, meter and console. A console is paired with each meter one time, with one confirmation. This pairing is the consent of the owner. **No test needs a code.**
One device can be console and meter, so two devices are enough. The exact permit, its checks and its state table: [console-and-meters.md](console-and-meters.md) §5 and §11.

1. A person starts the test on the console and names one or two meters.
2. The console gives each of the two its **permit**: a random secret, the role (receive or run), the address of the other one, the limits. One use, start within 30 s.
3. The load goes directly between the two devices, never through a third one. Both store the result in their own session; the console shows it.

Rules:
- **The meters do not trust each other.** Each trusts the console. The permit ends with the test, so no meter keeps a right to load another one.
- **"May start a load test" is a right of its own.** A console that can only view cannot start one.
- **The limits stay in the meters**: address rule, time, bytes, refusal in an outage. A console cannot switch them off, so a stolen console key is no load tool.
- **The console can disappear.** Each meter stops by its own clock. A stop on either meter always works.
- **The console tells all its other meters about the window.** This solves the known cost of section 9.2 for each paired meter.

**Order.** The keys and the permit (0717) come before 0708. The console (0718 to 0720) comes before the command (0711).

**The firewall.** linkwatch changes no firewall. That needs rights and an owner's yes that this plan does not have, and a rule that stays open is worse than
no test. The text on "Not measured" names the port. One fixed default port, so a person can permit it once; `--port` changes it.
- **Linux**: many desktops block the port. The text on "Not measured" names the firewall.
- **macOS**: the firewall has a list of permitted apps, and signed apps can enter it automatically [L12]. What a command line tool gets: not checked.
- **Windows**: the first run asks the person. "No", or a person without admin rights, makes a **block rule that stays** [L13]. The text must say this.

RFC 9097 demands for capacity tests: both hosts agree, a client-started handshake that a firewall can control, a limit on
simultaneous tests, and a rate limit [L3]. The rules above give the first three. TCP gives the fourth.

## 8. One device and the router

| Idea | What it gives | What stays unknown | Decision |
|---|---|---|---|
| Delay to the router, idle and under a download | Is the queue in the own Wi-Fi or behind the router? | How much the Wi-Fi carries: the line is usually the narrow part | **Exists**: 0635 (rows 8 to 13 of upload-test.md §5.3). No new task |
| Send UDP to the router and read the own retry counter (`NL80211_STA_INFO_TX_RETRIES`, `TX_FAILED` [L14]) | An estimate for one direction, away from the device | What arrived; the direction to the device, which matters more. No retries from `brcmfmac`, macOS. A router can treat it as an attack | **Trial by hand** (0716), D5 |
| **One device with a cable and Wi-Fi sends to itself through the router** | The Wi-Fi hop in both directions, loss, and a **true one-way delay**: one clock at both ends | If real adapters and routers permit it | **Trial by hand** (0716), D5 |
| A router with its own receiver | The same as two devices, without the second one | – | **Later.** OpenWrt has an `iperf3` package [L15]. The owner has no such router (0233 is blocked for the same reason) |

About the third row. Linux sends a packet for an own address back inside the kernel. The kernel text names `accept_local` "in combination with
suitable routing" to send it over the wire [L7]. This changes settings of the host: refused. A packet socket avoids it, but needs `CAP_NET_RAW` [L16], which
the unit does not have. So the trial uses a small program outside the product, run by hand. A good result leads to a new spec, not to code.

## 9. The session and the observer

### 9.1 The load is marked before it starts

1. The permit arrives. The service checks it and its own rules (section 7).
2. The service stores the event `load_test` with `phase: start` and an end time. Only then it opens the port or connects.
3. At the end the service stores `phase: result`.
4. No result (a restart in the test): the window ends at the end time of the start event.
5. No running service on one of the two devices: no test, and the text says how to start it.

**The load runs in the service, on its own thread** (changed 2026-12-22 with D3). The second device has no command, because nobody types there.
The reasons and the guards are in [console-and-meters.md](console-and-meters.md) §5.1. The tick loop must stay on time: 0713 counts late ticks and is the stop point.

### 9.2 What the window does. Four traps in the code of today

| Trap | What would go wrong | Rule |
|---|---|---|
| `Sample.speedtest_active` | `ingest.rs:335` puts such ticks into the delay "during speed tests". The full home Wi-Fi then makes `f_bufferbloat`, and the advice "turn on SQM", which is false | **The home test never sets this field** |
| `Record::Speed` | `ingest.rs:99` puts it into the speed of the internet and into the load of the shared line (`stages/shared_wan.rs`) | **No `Speed` record** |
| `SpeedTestFlag` (`lw-run/src/speedtest_flag.rs`) | It means two things: "scans wait" (`any()`) and "mark this path" (`iface()`) | The window uses only the first. A new `hold()` sets it |
| `own_load` of the live view (`lw-run/src/tick/open_run.rs:136`) | It reads only speed test and scan. An outage of 5 s from our load would alert as a network fault | The window counts as own load on the tested path |

(The first two paths are below `lw-core/src/analyze/`.) What the analyzer does:
- **The tested path.** Ticks in the window are own load, as heavy traffic is today (`ingest/record.rs:109`). They leave the usual delay, the usual channel load, and the
  time in state "degraded". An outage that overlaps the window is own load up to 45 s (`LOAD_EPISODE_MAX_S`). Longer: the rules of today.
- **Another path of the same device.** Its samples get no mark (owner, 2026-12-07, task 0354). Rule A15b (`stages/shared_wan.rs`) must **not** be copied as it is: it says that a
  speed test loads the *line*. This test loads only the router. So an outage of the other path is own load only when the router itself did not answer there. When the
  router answers and the internet does not, it is network evidence. The condition is added in that file, so the rule stays in one place.
- **Busy channel.** Each path of the device, also an idle Wi-Fi beside the cable under test, takes the window out of the busy readings: the load is ours.
- **Blind time** is the window plus the merge gap, about one minute. Nothing else is removed.
- **A third device in the home.** Without a notice it can store a busy channel or a short fault of the network (case A9 of [FAILURE-SCENARIOS.md](../FAILURE-SCENARIOS.md)). The console tells each paired
  meter (0727). That meter stores the event with the role `nearby`, and the rule for "another path" holds for all its paths. A device that is not paired stays a known cost.

The window is an **act** in the words of [feature-interaction.md](feature-interaction.md). It can only take blame away from the network, never add it.

**CPU of the measuring host.** The busiest core and late timers are read on both devices in the window (0684). A late tick there stays an observer
fact, as today. It makes row 4 true, and no path gets the blame.

### 9.3 The data

Event `load_test`, all fields optional except the first three:

| Field | Content |
|---|---|
| `id`, `phase`, `until` | random, the same on both devices; `start` or `result`; planned end |
| `role` | `ran`, `received`, or `nearby` (a test between two others: only `id`, `phase`, `until`, `role`) |
| `to_me`, `from_me` | for each direction: `mbps` (receiver's count), `bytes`, `secs`, `resent_bytes`, `rwnd_limited_pct`, `row` (the row of 5.2) |
| `me`, `other` | the facts of each end: `kind` (cable or Wi-Fi), `link_mbps`, `core_max_pct`, `late_ms`, `loopback_mbps`, `gw_idle_ms`, `gw_load_ms`, `os` |
| `err`, `stopped_by` | code |

- **`not read` is a missing field, never 0** (ADR 0024). Old readers know no `load_test` and read `Unknown`. For them the window is own heavy traffic
  (≥ 10 Mbit/s), so an old version discounts it too. Below 10 Mbit/s an old version can blame the network. Old sessions have no event: nothing changes.
- **No address, no name, no Wi-Fi name, no secret** in the event, the log or an export. The other device is "the other device". So masking has no work, and a test proves it.
- Size: below 1.5 KB per test (estimate). A file for each side is enough: `compare` joins two halves by `id`, and either half has the full result.

## 10. What is new, what is reused, and the conflicts

| Part | Reused from | New |
|---|---|---|
| Socket bound to the interface | `lw_sense::probe::tcp::bound_socket` | – |
| Rate with warm-up | `lw-speed/src/lib.rs` (the calculation in `fetch`): move it to one function for both | – |
| Receiver, control connection | – | module `pair` in `lw-speed` |
| Permit, its secret and its proof | crate `lw-meters` (0717) | – |
| Delay to the router, timer | `lw-check/src/calibrate.rs` | – |
| TCP values, busiest core | 0642, 0684 | the sender values of section 5.1 |
| From the command to the service | request files, the pattern of `mark_intake.rs` (0718) | one more kind |
| Place of the slow part | the words of upload-test.md §5.3 | one pure file `analyze/load_place.rs`. `queue_place.rs` (0635) stays the owner of the queue under *internet* load |

| Accepted decision or open spec | Conflict | Proposal |
|---|---|---|
| measurer-quality.md, decision 4: "Each service records a mark in its own session" and not "The devices talk to each other" | This test must talk: address, open port, permit | Decision 4 stays, word for word, for `calibrate --pair`: a comparison of readings needs no talk. This test is another function, and D1 asks. The result still lies in each session, so `compare` works from files |
| measurer-quality.md §5.1: no pair test for `tcp_info`, "two speed tests at one time disturb each other" | None | Here one test runs, with two ends. The entry stays |
| upload-test.md, option C (a receiver on another computer; draft) | The same receiver would exist two times | The receiver is built here only. It measures the home. It never answers a question about the line, so D1 of upload-test.md does not change |
| upload-test.md uses the protocol ndt7 | One protocol for both? | No. ndt7 does not define our code or the facts of the other end. Shared: the calculation and the rule "no receiver count, no speed" |
| [console-and-meters.md](console-and-meters.md) (0577; draft) | Two places for trust | None here. Pairing, keys and permit are there; the protocol, the limits and the result are here |
| feature-interaction.md §8: 0232 and others are outside the plan | One more function outside the plan | Same rule: after the collectors. Its event changes no conclusion about an outage except "own load" |
| FAULT-LAB.md | Deliberate load is in both | The lab keeps faults and the score. Here the window has a known start, end and rate, so the scorer can read it as truth. The lab can use this command for "heavy traffic on the same link" |

| Feature | Effect | Rule | Task |
|---|---|---|---|
| Internet speed test | Runs into the same minute | It waits; a missed test runs after the window | 0710 |
| Scans, LAN sweep, device history | Disturb the test | They wait, as for a speed test | 0710 |
| Usual channel load | The test would raise it | The window is out | 0710, 0636 |
| `calibrate --pair` | Own heavy traffic spoils a half | Its spec refuses such a half; no run at the same time | 0664 |
| `compare` | Two halves of one test | Joined by `id`, shown once | 0714 |
| Bad cable | "Cable was the limit" at 100 Mbit/s | The row names the link speed only; the cause belongs to 0221 | 0221 |
| Alerts | No alert for our own load | Section 9.2 | 0710 |
| Support pack for the provider | – | The home result goes in only with the comparison sentence. It never goes in as proof against the provider | 0712 |
| Evidence bundle | The event is in it | It has no private field | 0710 |

## 11. The steps

| Step | Task | Size | Depends | What exists after it |
|---|---|---|---|---|
| 1 | [0708](../../tasks/0708-load-test-1-receiver-and-protocol.md) receiver, protocol, limits (library) | m | 0642, 0717 | tests on loopback only |
| 2 | [0709](../../tasks/0709-load-test-2-facts-of-both-ends.md) facts of both ends | m | 0708, 0684 | – |
| 3 | [0710](../../tasks/0710-load-test-3-window-in-the-session.md) window in the session | m | 0708 | the load is never blamed on the network |
| – | [0717 to 0720](console-and-meters.md) pairing, console, permit | 4 × m | 0720: 0708, 0710 | the console can start a test |
| 4 | [0711](../../tasks/0711-load-test-4-commands.md) the command on the console; rows 1 to 6 | m | 0709, 0720 | **first useful version** |
| 5 | [0712](../../tasks/0712-load-test-5-against-the-internet-test.md) comparison with the internet test | s | 0711 | "the Wi-Fi was probably not the limit" |
| 6 | [0713](../../tasks/0713-load-test-6-one-real-pair.md) one real pair, 6 runs | s | 0711 | the limits of 5.1 are measured. Stop point |
| 7 | [0714](../../tasks/0714-load-test-7-name-the-slow-part.md) rows 7 to 10, report, `compare` | m | 0713 | the slow part has a name |
| 8 | [0715](../../tasks/0715-load-test-8-call-packets.md) call test | m | 0713 | loss per direction |
| – | [0716](../../tasks/0716-one-device-two-trials-by-hand.md) one device: two trials by hand | s | – | two numbers that decide |

Between steps 4 and 7 the screen prints rows 7 to 10 as "Cannot tell". ADR: "two devices talk for one test, after a permit". Task 0708 writes it.

## 12. The context list

| Item | Answer |
|---|---|
| Calibration | The test does not calibrate a signal. `calibrate --pair` stays for that. The limits of 5.1 come from 0713 |
| **Linux** | TCP values with sender limits [L1]. Busiest core: 0684. Cable speed: read today. Retries: by driver. Smallest kernel for the sender limits: not checked; a short answer of the kernel is "not read" |
| **macOS** | After 0678 (bind and link; today each bind fails: `lw-sense/src/probe/bind_other.rs`). Outgoing local connections need a permission, which a tool in Terminal and a launchd daemon get automatically [L12]. Repeated bytes and window are in `tcp_connection_info` (header read; not run). No time share of a closed window: the loopback number replaces it. Busiest core: V78 of the inventory, not built |
| **Windows** | Later, no machine exists. `TCP_INFO_v1` has the sender limits (`SndLimTimeRwin`) from build 20348 on; `v0` does not [L13]. Ping gives whole ms, so a rise of 5 ms is at the edge. Busiest core: not checked |
| Second device | Necessary. Its limits and facts are in the result. One without a running and paired linkwatch cannot take part |
| Cable and Wi-Fi | Section 2. A test names its interface; a device with both asks which one |
| No data | A missing field; rows 1 to 3 and 7. "Not measured" never says something about the internet |
| Something changed after the test | The comparison with the internet test needs the same access point and less than 1 hour. Nothing else reads an old test |
| Load and privacy | Sections 4.2, 7 and 9.3. CPU on a Raspberry Pi: not measured; 0713 or 0601 gives it |

## 13. How it is tested, and what was not checked

**In CI, without root:** both ends on loopback (steps 1, 3, 4, 8), the table of 5.2 as a table test (steps 4 and 7), old and new reader (step 3). A slow end is a test receiver that reads slowly.
**In CI, with root (network namespaces, a slow link by `tc`):** concept 2 of FAULT-LAB.md. Not necessary for steps 1 to 4.
**Only real hardware:** the Wi-Fi hop, the driver counters, a firewall, a Mac (0713).
**Only the owner:** the decisions of console-and-meters.md; the run of 0713 and 0716 in the home.

Refused: **iperf3 as a program** (the product starts no other program). **iperf3 as a protocol**: a client could talk to any computer and to OpenWrt, but iperf3 asks for no
permission by default, and it does not measure the delay to the router at the other end; we found no written protocol in its README and FAQ [L15]. Open it again when a router with the package exists.
**A public service for the home**: it measures the line. **A timer**: section 7. The other refused ideas: section 15. **IPv6** in the first version: the address rule is simple only for IPv4.

Not checked: the real speed of our receiver on a small computer; every limit of 5.1; the free default port;
the behaviour of the macOS and Windows firewalls with our program; echo limits of home routers; if routers bridge cable and Wi-Fi with their CPU.

## 14. Sources (all read 2026-12-22)

- [L1] Linux `struct tcp_info`: `tcpi_busy_time`, `tcpi_rwnd_limited`, `tcpi_sndbuf_limited`, `tcpi_bytes_retrans`. [include/uapi/linux/tcp.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/tcp.h)
- [L2] RFC 8085 §3.1, UDP senders "SHOULD perform congestion control". [rfc8085](https://www.rfc-editor.org/rfc/rfc8085.txt)
- [L3] RFC 9097, search for the capacity, time limits for lost messages, and the list of rules for tests. [rfc9097](https://www.rfc-editor.org/rfc/rfc9097.txt)
- [L4] RFC 6815 §5. [rfc6815](https://www.rfc-editor.org/rfc/rfc6815.txt)
- [L5] RFC 6349 §4. [rfc6349](https://www.rfc-editor.org/rfc/rfc6349.txt)
- [L6] RFC 1812 §4.3.3.6. [rfc1812](https://www.rfc-editor.org/rfc/rfc1812.txt)
- [L7] `icmp_ratemask`, `accept_local`. [Documentation/networking/ip-sysctl.rst](https://github.com/torvalds/linux/blob/master/Documentation/networking/ip-sysctl.rst)
- [L8] RFC 3550 §6.4.1, interarrival jitter. [rfc3550](https://www.rfc-editor.org/rfc/rfc3550.txt)
- [L9] RFC 7679, one-way delay and clocks. [rfc7679](https://www.rfc-editor.org/rfc/rfc7679.txt)
- [L10] RFC 8762 §4, stateful reflector. [rfc8762](https://www.rfc-editor.org/rfc/rfc8762.txt)
- [L11] RFC 9000 §8, address validation. [rfc9000](https://www.rfc-editor.org/rfc/rfc9000.txt)
- [L12] Apple: [TN3179, local network privacy](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy); [firewall settings](https://support.apple.com/guide/mac-help/mh11783/mac); [`struct tcp_connection_info`](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/netinet/tcp.h)
- [L13] Microsoft: [firewall rules](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules); [`TCP_INFO_v1`](https://learn.microsoft.com/en-us/windows/win32/api/mstcpip/ns-mstcpip-tcp_info_v1)
- [L14] `enum nl80211_sta_info`. [include/uapi/linux/nl80211.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/nl80211.h)
- [L15] iperf3: [README](https://github.com/esnet/iperf/blob/master/README.md), [FAQ](https://software.es.net/iperf/faq.html), license BSD with 3 clauses; [OpenWrt package](https://github.com/openwrt/packages/blob/master/net/iperf3/Makefile)
- [L16] `packet(7)`. [man7.org](https://man7.org/linux/man-pages/man7/packet.7.html)

## 15. Refused ideas, kept for later (owner, 2026-12-22)

Not planned and no task. Each one has the event that opens it again. The reasons against it are in sections 2, 3, 8 and 13.

| Idea | What it can give | Open it again when |
|---|---|---|
| Direct cable between two devices | The limit of the adapters, the drivers and one cable, without a router | The reference "both on a cable" is low and we must exclude the router |
| UDP at full speed | The capacity without the control of TCP | TCP gives much less than the link, and no row of 5.2 explains it |
| Load in steps | The load at which the delay starts to grow; a limit for SQM | A rule or an advice needs this number |
| Many small packets | The packet limit of a router CPU | A real router fails with games or many connections, but not with downloads. Then test the way to the internet, not home to home |
| Long run, 10 minutes and more | Heat, adapter resets, a bad cable | A real device fails only in a long run |
| Path MTU between two devices | A wrong MTU inside the home | 0643 finds an MTU fault that is not on the line |
| One device outside the home | The line from outside, both directions | The user has an own server, or the console works outside the home |
| iperf3 protocol | A test with a router or a computer without linkwatch | A router with the package exists (OpenWrt) |
| **A typed code for each test**, also as a second way beside the console (the owner said no, 2026-12-22) | A test before a console exists, and with a device that is not paired, for example the laptop of a guest | The owner asks for it. Reason against it: a person must go to both devices for each test, and there would be two ways to give a permit. Cost: the first test needs the tasks 0717 to 0720 first |
| Start by a timer | The home capacity over days | A person asks for it, and the load has a safe time of day |
| Faults on purpose | A score of the verdicts against a known truth | [FAULT-LAB.md](../FAULT-LAB.md) starts |
