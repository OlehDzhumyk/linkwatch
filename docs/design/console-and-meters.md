# One console, several meters

Status: accepted by the owner, 2026-12-23: option a for D2, D3 and D4. D1 is changed: a code of 4 digits that changes each minute (section 4.1). With K10 and K13 of [feature-map.md](feature-map.md). Task [0577](../../tasks/0577-meters-agree-on-the-network.md). Docs only: no code, and nothing here was run. Base: `26c2572c`.
Steps: tasks 0717 to 0727 (section 12). No work starts before the owner ends the pause.
Facts from outside carry a mark [C1]..[C12]: section 15, read on 2026-12-22, the pairing sources again on 2026-12-23. "Estimate": not a measurement. "Not checked": nobody looked. Paths without a prefix are below `crates/`.

## 1. Result in short, and the decisions

1. **Each installed linkwatch is a meter.** It measures alone, always, with or without a console.
2. **The console is the linkwatch service on one of the devices.** It keeps the list of paired meters and gives the permits, also when no browser is open. The browser is only its screen. So one device is console and meter at
   the same time, and two devices are enough.
3. **A device becomes the console when a person adds the first meter there.** Nothing asks for a role. A home with one device sees nothing new.
4. **Each meter is added one time, with one confirmation.** After it, no test needs a code: a person starts a load test at the console, and the console gives both meters a permit for this one test.
5. **The limits stay in the meters.** A meter trusts its console, never another meter. A stolen console key cannot go around a limit.

**The first useful step** is tasks 0717 to 0719: pair two devices, and see both in one list with their state, version and clock difference. **The first load test** comes after 0720 and 0711. Without the typed code it needs
four more tasks of size m than before (section 12).

| # | Question for the owner | Options (recommended first) | Reason for the first option |
|---|---|---|---|
| D1 | How does a person confirm a new meter, one time? | **Owner, 2026-12-23: the new meter shows 4 digits, they change each minute, and you enter them at the console.** The first proposal was 16 characters without a change | Quick to type. 4 digits are only safe with a password-authenticated key exchange, so 0717 gets one new library (section 4.1) |
| D2 | How many consoles can a meter have? | **a) One. A new console replaces the old one, after a confirmation on the meter.** b) Several | With one, two consoles can never give opposite orders. Your phone and your laptop can still both open the same console |
| D3 | How do finished measurements of two devices come together? | **a) The console copies a finished session when you ask for it. The meter keeps its own.** b) You copy the folder by hand, as today. c) The console copies all, always | a) makes "compare" one step. c) makes a second store of private data that nobody asked for |
| D4 | May somebody who listens on your network read what console and meter say? | **a) Yes, as with the web page of linkwatch today. They cannot change or repeat an order.** b) No: encrypt all | b) needs a new library, and the web page beside it stays readable. The reason to change is a console outside the home |

Main reason for the whole: two devices at two places show if a fault is in the home or behind the router, and one place must start them together.

Fixed by the owner on 2026-12-22, not asked again: no typed code for a load test, also not as a second way. One confirmation when a device is added is accepted. Reading of the coordinator, used here: "no code" is about each
test. D1 asked only which form the one confirmation has. Decided here, not asked: words, files, message format, limits, discovery by address, no automatic choice of a "better meter" yet.

## 2. The model

| Word | What it is | Where it lives | Ukrainian |
|---|---|---|---|
| **Meter** | The service that measures. Each installation is one | each device | вимірювач |
| **Console** | A list of paired meters, their keys, the looks at them, the permits, the results of shared tests | the service of one device, `lw-run` | пульт |
| **Screen** | A browser or a command that shows the console and gives it orders. It has a key of ADR 0021, never a key of a meter | phone, laptop, terminal | екран |

"The console is a browser for now" (owner, 2026-12-21) stays true for the person: what they see is a page. The part that holds keys and state must live when the page is closed, so it is the service. **The browser talks only
to the console, and the console talks to the meters.** This answers the open case of 0577 ("the browser must reach two meters"):
- A page of one device cannot read another device: the browser asks for an opt-in header of the other server [C1].
- Chrome asks for a permission before a page reaches the local network. Today this is for public pages only; an extension to all requests between local servers is planned [C2].
- A page that closes in the middle of a test would leave the meters without a console.

Rules:
- **Exactly one console for each meter** (D2). A home can have two consoles with different meters. They do not know each other.
- **A phone or a laptop without linkwatch** is a screen. It opens the page of the console and signs in as today.
- **A console that does not measure** is refused for now. Each service measures. Reopen it when a person wants a console on a device without a usable network path.
- **The first start**: no role, no question, no file, no request, no new page. `meters.toml` is missing, so the console loop does not run.
- **The automatic choice** (owner, 2026-12-21) is rule 3 of section 1. **By hand**: run `linkwatch meters add` on another device. Each meter that you add there leaves the old console. This costs one confirmation for each
  meter. A move of all keys in one step is refused: it would send keys over the network.

### 2.1 Rights

A meter gives its console three separate rights. The meter stores them; the console cannot raise them.

| Right | Allows | Never allows |
|---|---|---|
| `view` | State, version, paths, place name, clock; the list of sessions; the copy of a finished session (D3) | – |
| `control` | A new measurement with a place name | Settings, evidence level, delete |
| `load` | A permit for one test; the notice of a test between two others | A longer test, more bytes, another address rule |

**No right of a console reaches these**: keys and pairing, home mode, "everyone", the owner token, the device history (ADR 0026), the router check. A console key is not a `full` key, so ADR 0021 keeps its rule: only the host
gives rights. Default at pairing: all three. `linkwatch meters allow --view` gives only the first.

| Who, at the console device | Sees the meters | Starts a measurement or a load test | Adds, forgets, renames a meter |
|---|---|---|---|
| Command with `sudo` on this device; `host` key | yes | yes | yes |
| `full` key | yes | yes | 403 |
| `view` key | 403, the guest sees no meters (owner, 2026-12-23, [ui-pass.md](ui-pass.md) U4) | 403 | 403 |
| "Everyone" at home, `view = "open"` | 403 | 403 | 403 |

"Everyone" gets nothing here: that choice was a yes for one device, not for the others. The last three rows come with the web UI, in its one pass.

## 3. Discovery

**First version: by address.** The meter prints its addresses, and the person enters one at the console. After that nobody types an address again:

1. Each answer of a meter holds the addresses of all its paths. The console keeps them and tries them in turn.
2. If none answers, the console looks for the known MAC in the neighbour table (0692). It sends nothing for this. The signature then proves the meter (0724).
3. If this fails too: "does not answer", and the person can give a new address.

| Way | Gives | Cost | Decision |
|---|---|---|---|
| By address | Works over subnets and with blocked multicast | one line to type, once | **now** |
| mDNS and DNS-SD [C3] | A list to select from | Port 5353, multicast, a parser for foreign packets or a new dependency. Each device on the network reads the name of the computer and that linkwatch runs there. RFC 6762 itself assumes "cooperating participants" | **postponed** until a person has three or more meters, or the web UI needs a list. One rule is fixed: only in the 5 minutes of `meters allow` |
| A sweep of the subnet for port 8080; a server on the internet | The same list; works everywhere | It looks like an attack to a router and to other people; a third party knows the home | **refused** both |

**What a stranger on the network can learn**: that port 8080 answers and is linkwatch. This is so today. The new routes answer 404 while the meter has no console and no open pairing. With a console, a request without a good
signature gets an empty 401. In the 5 minutes of a pairing a stranger can see that one is open. **A guest or public network**: nothing is announced, so nothing must be switched off. The console sends a look only to a meter
that it knows. Presence on the network is never trust.

## 4. Trust

### 4.1 Pairing, step by step

ADR 0016 says: the new one shows, the owner approves. Here the new one is the meter. Its confirmation is a command on the meter itself, so ADR 0021 holds.

1. On the new meter: `sudo linkwatch meters allow`. It prints its addresses and a code of 4 digits, and waits 5 minutes. **Each 60 s a new code replaces the old one on the screen.** The old one works for 30 s more, so a person has time to walk and type. If the web listener is only on `127.0.0.1`, it says so and stops: no other device could reach it.
2. On the console: `sudo linkwatch meters add 192.0.2.20`. It asks for the code. The code is never an argument, so it is not in the history of the shell.
3. The console and the meter do a SPAKE2 key exchange with the code as the password [C9]: one message each way. Both get the same strong secret Z only if both used the same code. Then both compute
   `K = HMAC-SHA256(Z, "linkwatch pair 1" | both messages | both ids | rights)`.
4. The console writes K as "not confirmed" and proves it. The meter checks the proof, writes K, and proves it too. **The code and K never cross the network.** The code is used up.
5. Both screens show the result, with the name of the other device and the rights.

**Why the change of the code is not enough alone.** There are only 10 000 codes. If K came from the code by HMAC, a person who recorded the pairing could try all of them on an own computer in less than a second, also after the code
changed, and would have K for as long as the pairing lives. With SPAKE2 a recording gives nothing to try: each guess needs a new exchange with the meter while the code is open. The change each minute and the limit below stop those guesses.

| Rule | Value | Reason |
|---|---|---|
| Code | 4 digits, `0000` to `9999`, each one random and independent of the last | Owner. The random source of the system, without a preference for some digits |
| New code | each 60 s | The owner said 30 or 60 s. The two devices can be in two rooms, so 60 |
| Old code | works for 30 s after the change | Else a person who types at second 59 always fails. So at most two codes are good at one time |
| Wrong tries | 5 for one `meters allow`; then the window closes | An exchange can test both good codes: at most 5 × 2 of 10 000, so 0.1 % for a stranger (calculated) |
| What counts as a try | Each exchange that the meter answered and that has no good proof, also a broken one | Else a stranger stops before the proof and guesses without a limit |
| Exchanges at one time | one; without a proof it ends after 10 s | A stranger cannot open many |
| End of the command | Ctrl-C or a closed terminal ends the window; without a new code the last one ends after 90 s | A code is good only while a person can see it |

**How the exchange tests two codes.** The console sends two SPAKE2 messages, each with its own random value. The meter answers the first with the present code, and the second with the old code, if that still works. The console finds which
of the two proofs fits. A random value is never used two times (RFC 9382 §7 forbids it).

**A device in the middle** gets the same small chance on each side, for each code that the person types. After a wrong code the console asks again, at most 5 times. The rights and both ids are part of K, so a changed right breaks the proof.

**What a stranger can still do**: use up the 5 tries. Then the pairing does not work, and nobody gets a right. The meter says that the tries are used up and that it can be another device.

**The library.** `spake2` 0.4.0 of RustCrypto [C12]: only Rust, no `ring`, so `core-tree` stays green. It brings `curve25519-dalek` 4, `hkdf` 0.12 and `rand_core` 0.6. Two known weak points: it had no independent audit, and its own text says
that it is probably not constant in time. Both are acceptable here: a code lives for 90 s, 5 tries are possible, and K is not the code. Its messages do not follow the final RFC exactly (it is older); both sides are linkwatch, so this
costs nothing. `pake-cpace` [C12] is the second choice. We do not write a key exchange ourselves. 0717 looks at the versions again before the start.

### 4.2 The files

| File in the data dir, 0600, only the service writes | Holds | Why a new file |
|---|---|---|
| `console.toml` (on a meter) | id, name and K of its console, rights, day of pairing, last day of use, fingerprint of the owner token | An unknown kind makes the whole `web-guests.toml` bad (`lw-config/src/guests.rs:3`). An older version would then lock out every browser |
| `meters.toml` (on the console) | for each meter: id, name, place, K, addresses, MAC; the list "forgotten, not told yet" | The device can be a meter of nobody and the console of others |

**A new stored secret**: K itself, not its hash. A signature needs the key. ADR 0021 stores hashes, because a browser sends its secret each time; here nobody sends it. The worst case of a stolen file is section 4.4. The files
are never in a support pack, a bundle or a copied session (test in 0718).

The pairing ends: after `meters leave` on the meter, `meters forget` on the console, a new pairing, a new owner token of the meter (as each key of ADR 0021), or 90 days without a good request. The last rule needs a
synchronized clock, as the keys of the browsers do.

### 4.3 How a request is protected

| Choice | Somebody who listens | Somebody in the middle | Cost | Decision |
|---|---|---|---|---|
| Plain key in each request, as the cookie today | Reads the key and has all rights of the console | the same | nothing | **refused**: one listener could start load tests |
| **Signature of each request and answer** (HMAC-SHA-256 [C4]) | Reads the state of the meters, not the key | Can block or delay. Cannot change, repeat or invent | `hmac` 0.12.1 becomes a direct dependency. It is in `Cargo.lock` already, through `snmp2` | **recommended** (D4 a) |
| TLS with a pinned key ([C5]; `rustls` accepts raw public keys [C6]) | Reads nothing | Can only block | Our provider is `ring`. The gate `core-tree` forbids it in the core build, and it needs a C compiler (ADR 0019) | refused: the core would lose its rule |
| Noise with a shared key [C7], crate `snow` | Reads nothing | Can only block | `snow` and its cipher and curve crates; one audit, in 2024 [C8]. A second transport beside HTTP | **the next step** when D4 changes |
| Short code with SPAKE2 [C9] | – (only for the pairing) | – | One new dependency, `spake2`; its RFC is informational | **accepted for the pairing** (D1): 4 digits are not safe without it |

RFC 9421 defines signed HTTP messages, also with HMAC-SHA-256 [C10]. We take its two rules: sign all parts that matter, and use a value that stops a repeat. We do not take its format: nobody else talks to this interface, and
its parser is large.

**The signature, exact.** Each start of the meter makes a random `epoch` of 128 bits. The console counts its requests with `seq`.
- Request: `HMAC(K, "q" | epoch | seq | nonce | method | path | SHA-256(body))`. The meter takes it only with its own epoch and a `seq` above the last one.
- Each field has its length before it, so two different requests never give the same bytes. The console sends one request at a time to a meter.
- Answer: `HMAC(K, "a" | epoch | seq | nonce | status | SHA-256(body))`. So an old answer or an answer to another request does not fit.
- Wrong epoch or old `seq`: a refusal, signed for this `nonce`, with the present `epoch` and last `seq`. The console sends the request again one time.
- **No clock takes part.** A meter with a wrong date still works. A restart of either side needs one more round trip.

The routes are `/api/link/*` on the web listener that exists: no new network service. They look at no cookie and no Bearer. The guard sends them to their own check before the rules for browsers (`lw-web/src/access.rs:330`).
Body: at most 4 KB. All requests go from the console to the meter, so the console device opens no port for this.

### 4.4 Lost, stolen, sold

| Case | What it means | What the person does |
|---|---|---|
| The console is stolen, or its file | The thief must also be on the home network. They can read states and copy sessions, start a new measurement (one per 10 s, as today), and start at most 6 load tests per hour inside the home. No keys, no settings, no device history | `meters leave` on each meter, or pair a new console. Both work without the old one |
| A meter is stolen or sold | Its key opens nothing: a meter has no right at the console or at another meter. The old measurements on its disk are readable | `meters forget` at the console. On the device before a sale: remove the package with its data |
| A meter lies | It can send a wrong state or a wrong result about itself | Not detected. The number of a load test is what its receiver says |
| Somebody reads the traffic | States, place names and copied sessions, as with the web page today | D4 |
| Two devices from one copied disk | Both have the same id and K. The console sees one meter that changes | Pair one of them again. Not detected (known limit) |

## 5. The permit for one test

The console creates it, for a person who started the test. It has no timer. Each meter gets its own copy inside a signed request.

| Field | Content | Check by the meter |
|---|---|---|
| `v`, `kind` | 1; `load_test_tcp` | unknown: refused, "update linkwatch" |
| `id` | 128 random bits, the `id` of the event `load_test` | already seen since the start: refused |
| `role` | `receive` or `run` | – |
| `path` | the own interface | exists, is up, is on the session network, no tunnel |
| `peer`, `port` | address of the other meter; the port that the receiver opened (for `run`) | the address rule of [load-and-pair-tests.md](load-and-pair-tests.md) §7 |
| `max_s`, `max_bytes` | at most 60 s, 5 GB per direction | the smaller value of permit and own limit counts |
| `start_within_s` | at most 30 | counted from the arrival, with the own monotonic clock |
| `sealed` | the test secret S, 256 random bits, as `S xor HMAC(K, "permit", id)` | a listener cannot read S. The mask is used one time, because `id` is |

**Order.** (1) The console asks both meters if they are free. (2) The receiver gets its permit, applies its rules, stores the start of the window, opens the port and answers "ready". (3) The runner gets its permit, does the
same and connects. (4) Both prove S to each other with a random value of the other side; S never crosses the network. (5) The load runs between the two meters. (6) Both store the result; the console asks for it.

- **One use**: S ends with the first good connection. **Only `peer` is read**: another address is closed at once. After 10 wrong proofs the port closes.
- **Time**: all times are durations on the own clock. The time of day takes no part, so a clock difference has no effect.
- **The limits of a meter**, in its code, not in a setting: 60 s, 5 GB, one test at a time, at most 6 tests per hour, and each refusal of load-and-pair-tests.md §7 (outage, own traffic, open Wi-Fi). 0713 has two sessions of three runs with an hour between them, so a blocked port does not stop it. Each permit that stored a window counts, also when no byte was sent: else a stolen key could hide faults behind empty windows.
- **Stop**: Ctrl-C at the console, or `sudo linkwatch load-test stop` on any of the two meters. The other one notices within 2 s.
- **A blocked port**: if the runner cannot connect within 3 s, the console changes the roles one time, with a new permit. So one open port of the two is enough, and nobody must know which. The console remembers the roles that worked, so the next test uses one permit for each meter.
- **The own meter of the console** takes the same way through the same checks, without the network. There is no second set of rules.
- **Meters do not trust each other.** After the test, S is worth nothing. No meter can ask another meter for anything.

### 5.1 Who sends the bytes

The second device has no command that runs, because nobody types there. So **the service carries the load on both ends**. This changes §9.1 of load-and-pair-tests.md ("never in the service"). Reasons and guards:
- The download test already runs in the service (`lw-run/src/background.rs:252`).
- A second unit or a helper process would be one more part to install; the product starts no processes.
- The load gets its own thread with its own small runtime, so a busy transfer never stands before a tick. Buffers are fixed: below 1 MB (estimate).
- The thread has the priority of the service. A lower one needs a safe call that is not a dependency today (`lw-run/src/heavy_queue.rs:12`). 0713 counts late ticks and stops the plan if there is more than one per run.

## 6. Shared work: what is necessary now

| Idea of 0577 | Decision | Reason |
|---|---|---|
| Tell the other meters about a load test | **directly after the first load test**, 0727. With two devices nobody else must know | Else a third device stores a busy channel or a short fault of the network |
| One load test at a time | **now**, 0720 | The console starts one. Each meter refuses a second one by itself |
| One internet speed test at a time | **later**, 0726 | Two devices test for 8 s, each 6 h. They meet in about 0.1 % of the cases (calculated for random starts) |
| Choose the better meter | **later**, 0726, rule below | Needs two devices that ran for a week. A wrong choice loses the test on the good one |
| Shared scans, one store, one clock | **refused** | Each device must be able to measure alone. A shared store has two truths |

**The notice.** A third meter gets `{id, from now, at most 75 s}`. It stores the event `load_test` with the role `nearby`. The effect is that of "another path of the same device" in load-and-pair-tests.md §9.2: the window is
out of the usual channel load, and a short outage is own load only when the router itself did not answer. It can only take blame away. Because of this, a stolen key could hide faults with it. So notices have
their own limit of 6 per hour (K10). They do not use up the tests of this meter.

**The rule of 0726, fixed now so nobody invents it later.** Best first: cable, then Wi-Fi. Out: Observer Trust not clean, no answer in the last hour, on battery (when the platform gives it). A change only when another meter
was better for 24 hours. A pin by hand wins; if the pinned meter is gone, the automatic choice holds until it is back. The list shows the reason. Without a console each meter tests as today.

## 7. The clocks

**Measured, recorded, never set.** Each look gives four times. The difference is `((T2-T1)+(T3-T4))/2`, the formula of NTP, and the error is at most half of the round trip [C11]. The console takes the look with the shortest
round trip of the last ten. At home the error is some milliseconds (estimate; on a busy Wi-Fi more).

- With each look the console tells the meter the result. **The meter stores it in its own session**: event `clock_diff {console, diff_ms, err_ms}`, at the start, each hour, and after a change of more than 100 ms. So a copied
  folder is enough: two meters of one console have two differences to the same clock.
- **What `compare` gets** (0722). Today it only warns when a clock was not synchronized, and allows 2 s (`lw-core/src/compare.rs:43`). A clock that is wrong and says "synchronized" breaks the join without a word. New: a known
  difference of more than 0.5 s is taken out, and the text says so. **The 2 s stay**: a tick is 1 s, so a smaller number would promise more than the data have.
- A step of the clock in the session makes older differences invalid. Then the warning of today stays.

## 8. Start together, places, results

- **Start**: `sudo linkwatch meters start` begins a new measurement on all meters that answer. There is no "stop" in the product: a service always measures, and the only order is "new session" (`lw-run/src/control.rs:123`).
  So the "one button for start and stop" of 0577 is one button for a new measurement. Each meter answers for itself; one that fails does not stop the others.
- **Place**: each meter has a name (kitchen) and a place for the next measurement (`meters place`, 0723). The place goes into `point` of its own session, as today. A meter with a site file accepts only its own points and says so.
- **The same time**: the sessions start within some seconds. `compare` uses the time that they share, so this is enough.
- **Results** (D3). Today: copy the folder, then `linkwatch compare`. This stays and needs no console. With 0725: `sudo linkwatch meters fetch kitchen` copies one finished session to `<data_dir>/meters/<name>/`. The console
  cannot read only a result: `SessionResult` is a type for one process (`lw-core/src/analyze/session_result.rs:11`). A copy is read-only for the console, is deleted with `meters forget --data`, and has its own
  storage limit, a part of the total (K13). When the total is too large, the oldest copy goes first, because the meter still has the original. A copy never makes linkwatch delete an own session.
- **What never leaves the meter**: device history, keys, router passwords, settings, evidence bundles. The copy holds the files of one session and nothing beside it. The names of ADR 0026 are not in a session, so they do not
  travel.

## 9. Difficult cases

| Case | Result |
|---|---|
| Another version | `/api/link/state` says `v` and a list of what the meter can do. Unknown fields are ignored. No common entry for an action: "update linkwatch on {name}". Both keep measuring. The console offers no update in this version |
| Meter offline or asleep | "No answer since 21:40". No shared work, no error in its session. Its own sleep is an event as today |
| Laptop on battery | A person can start a test: they are there. No automatic work (0726) |
| Meter in another network | It stays paired and measures. The console compares the router MAC, else subnet and router address. Different: "in another network", no load test, no shared start |
| Other subnet, client isolation | By address, if the router lets it through. A load test needs one subnet and says so. With isolation: "does not answer" |
| Meter with cable and Wi-Fi | `kitchen:cable` or `kitchen:wifi`. Without the word and with two paths: the command asks |
| Address of a meter now belongs to another device | It cannot sign. The console shows "does not answer", never the other device |
| Web UI off on the meter | `meters allow` says it. The console part needs no web UI |

## 10. Installation, firewall, permissions

**One package, no choice at the installation.** Each role is there from the start and does nothing.

| | Linux | macOS | Windows |
|---|---|---|---|
| Meter | the unit of today | after 0678 (`linkwatch run` on a Mac), as a LaunchDaemon | later, no machine exists |
| Console | the same service. Its looks are normal outgoing TCP | the same. A daemon and a root program may use the local network without a question [L12] | not checked |
| Sandbox | **no change of the unit.** `RestrictAddressFamilies` has `AF_INET` (`deploy/linkwatch.service:46`), there is no `IPAddressDeny`, and the port is above 1023, so no new capability | – | – |
| Firewall | Meter: 8080, as for its web page. Load test: one more port on one of the two devices | Incoming TCP needs no local network permission [L12]. The application firewall: not checked | "No" at the question makes a block rule that stays [L13] |

**Commands reach their own service by request files**, as `mark` does (`lw-run/src/mark_intake.rs`): a folder that only root and the service can open. `web approve` uses the socket tables of Linux (LIMITS), so its way would
lock out a Mac. The right is the same: root on this computer is the host. Each code of `meters allow` is made by the command, one each 60 s, and lies in the request file until the service reads it. The service looks into this folder every 0.5
s (`mark`: 5 s), so a stop takes less than 2 s. A closed terminal stops nothing: the test then ends by its own limits.

## 11. State tables

**Pairing**

| # | State | Event | Expected |
|---|---|---|---|
| P1 | meter without a console | right code in time | both files written, both screens name the other |
| P2 | the same | no `meters allow` | 404; the console says "run `meters allow` there first" |
| P3 | code open | wrong code | refused, one try less, the code stays until its change. The console asks again |
| P3a | code open | the fifth wrong try, or a broken exchange as the fifth | the window closes, no code works. Both screens say it |
| P3b | code changed less than 30 s ago | the old code | accepted, as P1 |
| P3c | code changed more than 30 s ago | the old code | wrong code, as P3 |
| P3d | code open | the command on the meter ends | the window closes at once; when the command was killed, after 90 s at most |
| P4 | code open | 5 minutes over, or restart of the meter | the code is void; new `meters allow` |
| P5 | code open | a second `meters allow` | a new code, the old one is void |
| P6 | meter has console A | pairing with B | the command names A and asks. After the proof of B, A has no right |
| P7 | the same | `meters allow` and nobody comes | A stays |
| P8 | the console lost the last answer | – | the meter has the pairing, the console asks for the state with K. Good signature: done. Else "repeat" |
| P9 | the disk is full | – | the side that cannot write says so; no half pairing stays after P8 |
| P10 | the own address | `meters add` | "this is this device" |

**Permit**

| # | State | Event | Expected |
|---|---|---|---|
| T1 | both free | start | window stored on both, then the first byte |
| T2 | one refuses | – | its reason; the other gets a stop and stores "not started" |
| T3 | receiver ready | nobody connects in 30 s | port closed, window ends, "Not measured" |
| T4 | receiver ready | runner cannot connect in 3 s | roles change one time (section 5) |
| T5 | the same request a second time | – | refused by `seq`; no second test |
| T6 | the `id` a second time in a new request | – | refused by the meter |
| T7 | permit used | a second connection with S | closed |
| T8 | seventh test in one hour | – | refused by the meter, also if the console says yes |
| T9 | test runs | restart of one meter | the other stops within 2 s; the window of the restarted one ends at `until` |
| T10 | the clock of a meter is wrong by a day | – | the same as T1 |

**Console gone and back**

| # | State | Event | Expected |
|---|---|---|---|
| G1 | no test | the console is off | the meters measure; nothing in their report changes |
| G2 | test between two other meters | the console disappears | the test ends by itself; both sessions have the result |
| G3 | the same | the console is back in 10 minutes | it reads the result with `id` |
| G4 | the console was one of the two | it disappears | the other one stops within 2 s |
| G5 | the notice was sent, the test did not start | – | the third meter ends its window at the end time. Cost: 75 s with less blame |

**Revoke**

| # | State | Event | Expected |
|---|---|---|---|
| R1 | meter answers | `meters forget` | the meter deletes K, then the console does |
| R2 | meter offline | `meters forget` | gone from the list at once. K stays in "forgotten, not told yet" for 90 days, only to say goodbye |
| R3 | it returns | – | it gets the order, both delete K |
| R4 | it never returns | 90 days | the console deletes K; the meter ends its side by the rule of 90 days |
| R5 | on the meter | `meters leave` | at once, also without the console. The console shows "{name} left" at the next look |
| R6 | a test runs | R1 or R5 | the test stops first |

## 12. The steps

| Step | Task | Size | Depends | What exists after it |
|---|---|---|---|---|
| 1 | [0717](../../tasks/0717-console-1-keys-and-signatures.md) keys, signature, permit (library) | m | – | tests only |
| 2 | [0718](../../tasks/0718-console-2-the-meter-side.md) the meter: `meters allow`, `leave`, link routes | m | 0717 | a meter that can be paired |
| 3 | [0719](../../tasks/0719-console-3-the-console-side.md) the console: `meters`, `add`, `forget`, `rename` | m | 0718 | **first useful step**: both devices in one list |
| 4 | [0720](../../tasks/0720-console-4-permit-for-one-load-test.md) permit, order of the test | m | 0719, 0708, 0710 | tests on loopback |
| 5 | [0711](../../tasks/0711-load-test-4-commands.md) `linkwatch load-test` | m | 0709, 0720 | **first load test** |
| 6 | [0727](../../tasks/0727-console-11-tell-the-other-meters-about-the-load.md) notice to the other meters | s | 0720 | needed from the third device on |
| 7 | [0721](../../tasks/0721-console-5-clock-difference-in-the-session.md) clock difference in the session | s | 0719 | |
| 8 | [0722](../../tasks/0722-console-6-compare-uses-the-clock-difference.md) `compare` uses it | s | 0721 | |
| 9 | [0723](../../tasks/0723-console-7-start-together.md) start together, places | s | 0719 | |
| 10 | [0724](../../tasks/0724-console-8-new-address-and-other-network.md) new address, other network | s | 0719, 0692 | |
| 11 | [0725](../../tasks/0725-console-9-fetch-a-finished-session.md) fetch a finished session | m | 0719 | D3 |
| 12 | [0726](../../tasks/0726-console-10-one-speed-test-for-the-home.md) one speed test for the home | m | 0719 | blocked until two devices ran for a week |

**The price of "no code", honestly.** With a typed code the first load test needed 0642, 0684 and four tasks of size m (0708 to 0711). Now it needs eight: 0717, 0718, 0719 and 0720 are new. So the load test part is about
twice as large (counted in tasks, not in days). 0717 to 0719 do not need a collector, but the order of the owner puts the collectors first. What the price buys: 0719 is useful alone, and steps 6 to 12 need the same base. The
web UI pages of the console come with the one UI pass at the end. No task here has a layout.

**Later ADRs**: "One console, paired once, signed requests" (0718 writes it) and "Two devices talk for one test, after a permit" (0708).

## 13. Conflicts with accepted decisions, and the context list

| Decision | Conflict | Proposal |
|---|---|---|
| measurer-quality.md, decision 4: devices do not talk for `calibrate --pair` | The console could start both halves in the same second | **No change.** The person must put the devices side by side and change their places anyway, so they are at both. Only the "within one minute" would go. Files keep working without a console. The owner can open it after 0722 |
| ADR 0021: hashes only, only the host gives full access | K is stored readable; a new kind of key | Other files, other routes, no right over keys (2.1, 4.2). The rule stays word for word |
| ADR 0016: a code of 8 characters | 4 digits here | Another purpose and another method: here the code is the password of a key exchange. The browser code does not change |
| load-and-pair-tests.md §9.1: the load is never in the service; a test runs without a service | Both change (5.1) | That text is corrected in this branch. A test now needs the service on both devices |
| Draft in 0577: with two consoles the last one wins | One console per meter | D2. Two screens of one console: the last order wins, as today |
| ADR 0026: history stays on its computer. ADR 0014: only the token file opens the listener | None | No route to the history (test in 0718). `meters allow` never changes the address |
| feature-interaction.md: windows of the observer | One more role, `nearby` | It can only take blame away |

| Context | Answer |
|---|---|
| Calibration | None here. `calibrate` stays on each device. The clock difference is the only value measured between two devices |
| Linux / macOS / Windows | Section 10. First Linux with Linux. A Mac after 0678 and one real run (0713) |
| Second device | Its own service, its own session. Only linkwatch can be a meter |
| Cable and Wi-Fi | The link uses any path that answers. A test names its path |
| No data | "No answer since", "not known". Never 0, never "good" |
| Something changed after the pairing | Address, network, version, adapter: section 9. New owner token: the pairing ends. New adapter: the MAC is learned at the next answer |
| Load and privacy | One look per 60 s and meter, below 2 KB (estimate); each 5 s while a person looks. The journal has names only at debug level, never a key, a code or an address. Section 4.4 |

## 14. Texts, refused ideas, not checked

| Text | English | Ukrainian |
|---|---|---|
| Code on the meter | On the console, run: sudo linkwatch meters add {address}. Then enter this code: {code}. A new code comes in {n} s. | На пульті виконайте: sudo linkwatch meters add {address}. Потім введіть цей код: {code}. Новий код з'явиться через {n} с. |
| Rights | This console can see this meter, start a new measurement and start a load test. It cannot change settings or access. | Цей пульт зможе бачити цей вимірювач, починати нове вимірювання і запускати тест навантаження. Змінювати налаштування чи доступ він не зможе. |
| Replace | This meter already has a console: {name}. The new one replaces it. Continue? | Цей вимірювач уже має пульт: {name}. Новий його замінить. Продовжити? |
| Paired | Added: {name}. You do not need a code for it again. | Додано: {name}. Код для нього більше не знадобиться. |
| Wrong code | This code is not right. Enter the code that the meter shows now. Tries left: {n}. | Код неправильний. Введіть код, який вимірювач показує зараз. Залишилося спроб: {n}. |
| No tries left | 5 wrong tries: adding is closed. If it was not you, another device on the network tried. To start again: sudo linkwatch meters allow | 5 невдалих спроб: додавання закрито. Якщо це були не ви, то пробував інший пристрій у мережі. Щоб почати знову: sudo linkwatch meters allow |
| Not open | {address} does not wait for a console. Run there first: sudo linkwatch meters allow | {address} не чекає на пульт. Спершу виконайте там: sudo linkwatch meters allow |
| Not reachable | Other devices cannot reach this meter: its web page is open only on this computer. | Інші пристрої не можуть з'єднатися з цим вимірювачем: його вебсторінка доступна лише на цьому комп'ютері. |
| No answer | {name}: no answer since {t}. It measures alone if it is on. | {name}: не відповідає з {t}. Якщо він увімкнений, то вимірює сам. |
| Other network | {name} is in another network. It measures there; tests together are not possible. | {name} в іншій мережі. Там він вимірює далі, але спільні тести неможливі. |
| Version | {name} has an older linkwatch and cannot do this. Update it. | На {name} старіша версія linkwatch, і вона цього не вміє. Оновіть її. |
| Clock | The clock of {name} differs by {n} s. linkwatch does not change it. | Годинник на {name} відрізняється на {n} с. linkwatch його не змінює. |
| Forget | {name} is removed. If it is off now, it gets the message when it returns. | {name} вилучено. Якщо він зараз вимкнений, то дізнається про це, коли повернеться. |
| Left | This meter has no console now. It keeps measuring. | Цей вимірювач більше не має пульта. Він вимірює далі. |
| Started | New measurement on {n} of {m} meters. Not started: {names}. | Нове вимірювання почали {n} з {m} вимірювачів. Не почали: {names}. |
| Too many tests | Not started: {name} had 6 tests in the last hour. Try again at {t}. | Тест не розпочато: на {name} за останню годину вже було 6 тестів. Спробуйте о {t}. |

| Refused or postponed | Why | Open it again when |
|---|---|---|
| Trust between meters, a mesh, a meter that passes orders on | Each device would keep keys or orders of the others | A home has meters that the console cannot reach |
| The meter calls the console | A second direction, and the console must open a port | Meters change their address often, and 0724 does not find them |
| QR code for the pairing | It needs a phone that is a console | The web UI pass |
| Move all meters to a new console in one step | Keys would cross the network | Encryption (D4 b) exists |
| Load over port 8080 | It would save one firewall rule. But that listener is not bound to one path, so a device with cable and Wi-Fi could answer over the wrong one | – |
| Update of a meter from the console | It needs the right to install software | After a signed update exists |

**Not checked**: all times and sizes on real devices; if desktop firewalls let the console reach 8080 of a meter; the application firewall of macOS; `linkwatch run` on a Mac with a second device; the MAC way of 0724 on a Mac
(there the MAC is a placeholder, so it will not work); how large a session is on a slow Wi-Fi; if the load thread delays ticks on a small computer (0713). The pairing and the signature format have no outside review: 0717 needs a security
review before 0718. `spake2` was not built here.

## 15. Sources (all read 2026-12-22; [L12] and [L13] are in load-and-pair-tests.md §14)

- [C1] Fetch, section "CORS protocol": sharing a response with another origin "needs to be an opt-in mechanism". [fetch.spec.whatwg.org](https://fetch.spec.whatwg.org/#http-cors-protocol)
- [C2] Chrome, Local Network Access, from version 142: public pages need a permission; "In the future, we plan to extend these protections to cover all cross-origins requests going to destinations on the local network". [developer.chrome.com](https://developer.chrome.com/blog/local-network-access); specification [wicg.github.io](https://wicg.github.io/local-network-access/)
- [C3] RFC 6762 §3 and §21 (mDNS), RFC 6763 §15 (DNS-SD). [rfc6762](https://www.rfc-editor.org/rfc/rfc6762.txt), [rfc6763](https://www.rfc-editor.org/rfc/rfc6763.txt)
- [C4] RFC 2104, HMAC. Its section 3 discourages keys below the length of the hash. Here the key is the 256-bit secret Z of the exchange, not the code. [rfc2104](https://www.rfc-editor.org/rfc/rfc2104.txt)
- [C5] RFC 7250, raw public keys in TLS, bound "out-of-band". [rfc7250](https://www.rfc-editor.org/rfc/rfc7250.txt) [C6] `rustls`, `ServerCertVerifier::requires_raw_public_keys`; providers `aws-lc-rs` and `ring`. [docs.rs/rustls](https://docs.rs/rustls/latest/rustls/client/danger/trait.ServerCertVerifier.html)
- [C7] Noise, section 9, pre-shared symmetric keys. [noiseprotocol.org](https://noiseprotocol.org/noise.html) [C8] `snow`, README, "Security": one audit by Trail of Bits (2024-03). [github.com/mcginty/snow](https://github.com/mcginty/snow)
- [C9] RFC 9382, SPAKE2: a shared password gives a strong key without disclosing it; an individual opinion of members of the research group, not the winner of its selection. §7: random values must not be reused, and received elements must be checked. Read again 2026-12-23. [rfc9382](https://www.rfc-editor.org/rfc/rfc9382.txt)
- [C10] RFC 9421 §3.3.3 (HMAC) and §7.2.2 (replay). [rfc9421](https://www.rfc-editor.org/rfc/rfc9421.txt)
- [C11] RFC 5905 §8: offset and delay; half of the delay is the part of the round trip in the maximum error. [rfc5905](https://www.rfc-editor.org/rfc/rfc5905.txt)
- [C12] crates.io and the README of `spake2` ("never received an independent third party audit"; "probably not constant-time"), read 2026-12-23. [crates.io/crates/spake2](https://crates.io/crates/spake2), [github.com/RustCrypto/PAKEs](https://github.com/RustCrypto/PAKEs); `pake-cpace` 0.1.8 of 2026-12-10: [crates.io/crates/pake-cpace](https://crates.io/crates/pake-cpace) (only its page data was read)
