# Feature map: planned features and their conflicts

Status: in use as the map of conflicts; the drops and decisions below are accepted (owner 2026-12-23). The order of work is HANDOFF.md section 3, and `depends` in the task files wins. Row numbers of HANDOFF section 4 are those of 2026-12-23. Docs only. Base: c8573595; the states of sections 1 and 3 are of 2026-12-25, base ec6a67a9 (task 0856).
It changes no decision. Applied by the coordinator on 2026-12-23: K2, K6, K14, K20, K22, K24, the dependencies of section 4 row 1, K19, and for K3 the text of `delete --all`.
New tasks: the traffic lock (K5) is 0760, "same network" (K1) is 0761, E3 of 0221 (K19) is 0762, the stricter pack (K15) is 0763.
Accepted by the owner, 2026-12-23: the drops 0716, 0726 and 0559, the shared registration files (K9), the recording window (K21), and the console rows (K10, K13, the notice): applied to console-and-meters.md, 0725 and 0727.

- The analysis of the signals has its own map: [feature-interaction.md](feature-interaction.md) (accepted). This file does not repeat it.
- The open decisions of the owner are in section 4 of [HANDOFF.md](../../HANDOFF.md). Here `#8` means row 8 of that table.
- Direction of the owner: all data of each platform first, then the analysis, the web UI last in one pass.

**The main results.**

1. A Mac has no router MAC and no Wi-Fi name. The rule "same network" then says "same" for two homes with equal private addresses (K1). This must be closed before the first Mac recording.
2. The DNS test that proves an interception and the fault lab can use the same address (K2). The lab can then make a false proof.
3. Active traffic has no common lock. One flag exists, for the internet speed test, in one process. The planned features need more (K5).
4. All 16 Linux collectors with a file list share files in pairs: 120 of 120 pairs. Without a rule for these files, five workers cannot help (K9).
5. The first load test needs 13 tasks. Four of them are there only for the busiest core and the late timers, and the design accepts "not read" for these (section 4).

## 1. The features

Platforms: L = Linux, M = macOS, W = Windows. "2nd" = what a second device with linkwatch adds. All rows are for cable and Wi-Fi, if the row does not say other.

| # | What a person gets | Spec | Tasks | State | Waits for | Platform | 2nd |
|---|---|---|---|---|---|---|---|
| F1 | Room in the shared files, one bound for events | architecture review 15 | 0750 to 0753 | built | – | all | – |
| F2 | "Not read" is visible in the session | [lan-and-web](lan-and-web-collection.md) 1.1 | 0667 | built | – | L, later all | `compare` can trust an empty value |
| F3 | Who refused a probe, late answers, which target failed, path MTU | same, group A; [path-trace](path-trace.md) | 0642, 0643, 0668, 0669 | 0642, 0668 built; 0643, 0669 open | – | L; M in 0756, 0679 | – |
| F4 | Addresses, lease, IPv6 routers, neighbour and route counts | same, group B; [inventory](collection-inventory.md) V1 to V8 | 0670, 0671, 0682 | accepted, open | 0670: 0763; 0682: 0670, 0671, 0692 | L; M part in 0689 | same LAN facts from two places |
| F5 | DNS: invented answers, interception | lan-and-web 3.4 | 0672 | accepted | 0760, one day of test N | L | – |
| F6 | Captive portal, metered line, stages of the speed test; an HTTP probe (off) | lan-and-web 4 | 0674, 0675 | accepted | 0675: 0674, 0760 | L | – |
| F7 | Wi-Fi: kernel notices, airtime, failed connections (Wi-Fi only) | [platform-maximum](platform-maximum.md), inventory | 0649, 0673, 0685 | 0649, 0685 built; 0673 open (the rest of 0685: 0847) | 0673: 0763 | L; M in 0679 | two radios see the same channel |
| F8 | The own computer: counters, CPU, queues, bus, heat, clock, watchdog | inventory | 0650, 0651, 0677, 0683, 0684, 0686, 0688 | 0650, 0677, 0683, 0684 built; 0651, 0686, 0688 open (the rest of 0683: 0844) | 0686: 0684, 0762 | L; M in 0689 | – |
| F9 | Cable: speed that both sides offer, energy saving (cable only) | [ethernet](ethernet-telemetry.md) | 0762 (step E3), 0221 (the rest) | 0762 accepted, open; 0221 blocked | 0221: #4 (a bad cable) for E7, and 0762 | L | – |
| F10 | Router: second NAT, open ports, restart | [router](router-telemetry.md), inventory | 0687; 0233, 0234 | 0687 built; others blocked | a router with OpenWrt | all | – |
| F11 | A Mac records a session | [facts](platform-facts.md), platform-maximum 4 | 0756, 0757, 0678, 0679, 0689 | accepted, open | 0678: 0632, 0756, 0757, 0761 | M | a second place in the home |
| F12 | Windows records a session | platform-maximum 5 | 0680, 0681 | blocked | #4 | W | same |
| F13 | A session says which signals it has | [signals](platform-signals.md) | 0703, 0632; then 0629 to 0631, 0754 | 0626 to 0628 built; the rest accepted, open | 0703 before 0632 | all | `compare` of two platforms |
| F14 | A list of the devices at home, with a yes, delete, hiding | [home-devices](home-devices.md) | 0691 to 0697 | accepted, open | – | L; on M no yes is possible | each device has its own list |
| F15 | Several devices, one console | [console](console-and-meters.md) | 0717 to 0725 (0726 dropped, 0727 blocked) | accepted (owner 2026-12-23), open | 0717 first | L, M | is the feature |
| F16 | A load test between two own devices | [load test](load-and-pair-tests.md) | 0708 to 0715 (0716 dropped; 0713 blocked: a real pair) | accepted, open | F15; 0713 also 0684 | L, M | is the feature |
| F17 | Is a reading of this adapter good; two devices side by side | [measurer](measurer-quality.md) | 0660 to 0666 | 0662 built; 0660, 0661, 0663 to 0666 accepted | 0660 first; 0664 a real pair | L | `calibrate --pair` |
| F18 | How often is the verdict right | [fault lab](fault-lab.md) | 0740 to 0746 (0747, 0748 blocked) | accepted (owner 2026-12-23), open | 0740 first | L | level (d), later |
| F19 | The analysis reads the new data | feature-interaction | 0600, 0599, 0629, 0635, 0637, 0644 to 0646, 0652, 0655 to 0659, 0704 | accepted; paused | the collectors | all | see that file |
| F20 | Upload test | [upload](upload-test.md) | 0232 (dropped) | **postponed: not planned** | – | – | – |
| F21 | Packages, images, phone, CVE, web UI rest | – | 0409 to 0411, 0430, 0485, 0537, 0605, 0617 to 0621, 0601 and others | 0618, 0619 built; the rest later | #4, #5 | – | – |

## 2. The conflicts

Severity: **A** a false answer, a privacy leak or lost data. **B** double or useless work. **C** a wrong order.
`home:54` is a line of `home-devices.md`. Other short names: `mode` home-mode, `lan` lan-and-web-collection, `con` console-and-meters, `load` load-and-pair-tests, `lab` fault-lab, `inv` collection-inventory, `fi` feature-interaction.

Applied on 2026-12-23: K2, K6, K14, K19, K20, K22, K24, and the text of `delete --all` of K3. These rows show the conflict as it was before.

### 2.1 Identity and facts

| # | Sev | Conflict and evidence | Proposal | Task |
|---|---|---|---|---|
| K1 | **A** | **"Same network" has five rules.** (1) `crates/lw-core/src/target_network.rs:15,29`: without a MAC, equal router address and subnet are `Same`. (2) `crates/lw-core/src/compare.rs:91-96`: the same facts are only `Likely`. (3) `mode:194-206` refuses them ("too weak"). (4) `home:53`: MAC and subnet. (5) `con:236`: "router MAC, else subnet and router address". On a Mac the MAC and the Wi-Fi name are missing. So a Mac that moves between two homes with equal private addresses continues one session. A console calls the two homes one network, and the refusal "foreign network" (`load:186`) lets a load test start | One function in `lw-core` with `same`, `likely`, `different`, `not known` and the reason. `same` needs a real MAC. A new link with a missing MAC is at most `likely`. An action (load test, sweep, shared start) needs `same`, or a question to the person. For the session on a Mac: after a change of the link the session goes on, but it stores "network not proved", and no text says "the same network" across this point. It splits only when another fact differs (DHCP server, hash of the public address) | before 0678; 0719, 0724, 0710. 0693 and 0700 keep their rules |
| K2 | **A** | **Test N** asks `192.0.2.1`, "where no server can be" (`lan:204`), and an answer "proves an interception" (`lan:217`). The lab uses "only documentation addresses (RFC 5737)" and has a DNS server (`lab:110,130`). That server or router can have this address | The lab never uses `192.0.2.0/24` for a network. The probe N has one row in the lab later: a real interception | 0741 |
| K3 | **A** | **Two stores of devices.** `home:16`: "One file holds everything … One delete removes them all." `con:114`: `meters.toml` has names, addresses and the MAC of each meter. After "delete all" these stay, and the text of `home:249-254` does not name them. 0724 also searches the neighbour table for this MAC without the yes of F14 | The two files stay: a paired meter is not a found device. "Delete all" names the paired devices and `meters forget`. A lookup of a known MAC needs no yes, because it stores nothing new. A paired meter in the list of devices takes its label from `meters.toml` only at display time | 0697, 0719, 0724 |
| K4 | B | **Two clock facts.** Offset to the time service (`lan:131`, 0667) and difference to the console (`con:211`, 0721). Both can be there and disagree | `compare` uses `clock_diff` with the same console id first, then the two offsets with their errors, else today's rule. They are never added | 0722 |
| K6 | B | **"Not read" has several forms.** The event `reader_state` (`lan:31-46`), the `Signal` set (0632), a "source is open" mark (0649), "the first reading" (0650), `not_seen` lists | A new reader writes `reader_state` and nothing of its own. The `Signal` set speaks only of a platform and of a signal that a rule reads (`lan:44-46`). So 0649 and 0650 come after 0667 | 0649, 0650 |
| K7 | B | **One happening, several events.** Captive portal: NetworkManager state (0674), HTTP redirect (0675), DNS answer (0672). Router does not answer ARP: `rtnl_events`, 0682, MF14 (0689). Load: `speed`, `load_test`, own traffic. TCP repeats: 0642 (own socket), 0683 (whole host), `load_test` (`load:280`) | Collect all of them raw. Each field text says the scope: socket, path or host. Only one later rule joins them, as `fi` does for its groups. No collector writes a conclusion such as "portal" | 0672, 0674, 0683 |
| K8 | B | **The neighbour table has two readers:** 0692 (`neighbours.rs`) and 0682 (`neigh_counts.rs`). The own sweep makes up to 253 ARP searches (`home:313`), so the counters of failed searches (V2) and ARP rise because of us (guess; not measured) | One dump, two users: 0682 counts from the reader of 0692. The record of the sweep has its start and end, so a reader can remove that time | 0682, 0692 |

### 2.2 Active traffic: who may send now

| # | Sev | Conflict and evidence | Proposal | Task |
|---|---|---|---|---|
| K5 | **A** | **No common lock.** `crates/lw-run/src/speedtest_flag.rs:9` holds one interface, in the memory of the service. The sweep (`observer.rs:107`), scans and the busy channel read it. `load:253` adds `hold()`, but only in 0710; 0672, 0674, 0675 and 0694 come earlier. `calibrate` is another process: `load:190` refuses "calibrate on either device", but nothing can see it. No spec names a rule for path MTU, ISP hop search, reverse DNS or STUN | One small task before 0672: the flag becomes one owner of heavy traffic with a kind, a path and an end time. The table below is its rule. `calibrate` and `check --deep` ask the running service through a request file, or say "a test runs" | **new task**; 0672, 0675, 0694, 0663, 0710 use it |
| K10 | C | **The limit of 6 tests per hour.** Each permit counts, also an empty one, and each notice (`con:175`, 0720, 0727). A blocked port needs a second permit. 0713 needs six runs. One blocked port or one mistake makes the last run impossible for an hour | The limit stays. 0713 plans two sessions of three runs with an hour between them. A notice gets its own limit of 6. Price: a stolen console key can mark at most 6 × 75 s more per hour as own load | 0713, 0727 |
| K11 | B | **The lab starts a program with all probes.** Test N, sweep, speed test and UPnP run inside a fault window of the lab, and the score then depends on them | The lab config names each active feature as on or off. The report prints this list. The defaults of the product stay on, except the internet speed test | 0741 |

The proposed table. A higher row wins; a lower row waits or is skipped with a count. A tick never waits.

| Order | Traffic | During an outage | While a higher row runs |
|---|---|---|---|
| 1 | Probes of the tick, incident trace | runs | – |
| 2 | Load test between two devices (a person asks) | refused, also 60 s after | refused if a speed test runs |
| 3 | Internet speed test | as today | waits; runs after the window |
| 4 | `calibrate`, `check --deep` (a person asks) | runs, says so | says "a test runs", does not start |
| 5 | Path MTU, ISP hop search, Wi-Fi scan | as each spec says | waits |
| 6 | HTTP probe, DNS tests R and N, STUN | runs (a portal is interesting then) | waits; HTTP 60 s more |
| 7 | LAN sweep, reverse DNS names, UPnP poll | sweep waits | waits, one round can be lost |

### 2.3 Consent, files, configuration, visibility

| # | Sev | Conflict and evidence | Proposal | Task |
|---|---|---|---|---|
| K12 | B | **Six kinds of yes with different ends** (table below). "Full access for everyone" ends with a new token, the yes of the device history does not. The HTTP probe takes its yes from the config (`lan:272`); the history forbids exactly that (`home:293`) | Keep the six; do not make one general permission. Each command and page uses the same three facts: who gave it, for what, when it ends. `linkwatch check` prints them in one block. The difference for HTTP is right: it sends to a server that the user names and stores nothing about other people | 0697, 0718 |
| K13 | **A** (lost data) | **Copied sessions against own sessions.** `con:223-225`: copies in `<data_dir>/meters/<name>/` count for the storage limit. The code of today does not see two levels down (`crates/lw-store/src/retention/scan.rs:40-60`). When 0725 adds them as other bytes, `plan.rs:93-104` deletes the oldest days of the **own** sessions until the total fits | Copies have their own limit, part of the total. When the total is too large, the oldest copy goes first, because the meter still has the original | 0725 |
| K14 | C | **`[web]` has two meanings.** `lan:271` puts `urls`, `paths`, `interval_s`, `expect` in `[web]`. That table is the web server (`crates/lw-config/src/config.rs:155`), with `deny_unknown_fields` | New table `[http_probe]`. DNS has `[dns_tests]` already | 0675 |
| K15 | **A** | **The support pack shows more than the guest view.** Guests see no raw total, no device, no address (`lan:130`, `home:350`). The pack `standard` shows IP addresses and Wi-Fi names (#12). **Decided and built in 0763:** the default for `isp` and `landlord` is `strict`; the gate for 0670, 0673 and 0682 is met; 0875 is open. The pack goes to other people, so it needs the stricter rule, not the weaker one. A later rule that reads a new collector can bring more such values into it | Decide #12 before the analysis writes the first new line into the pack. No value of 0670, 0673 or 0682 enters `standard` before that | new task after #12 |
| K16 | B | **Files of the data folder have different ends.** Sessions: retention. `device-history.json`: own ages. `meters.toml`, `console.toml`, `home.toml`, keys: until a person removes them. Packages keep the folder at removal (`home:269`) | One table in `docs/STORE.md`: file, content, who deletes it, in the pack or not. INSTALL has one paragraph "remove all data" | 0697, 0718, 0719 |

| Yes | Who gives it | Scope | It ends |
|---|---|---|---|
| Browser key (`view`, `full`, `host`) | host, or `full` for `view` (`mode:43-48`) | one browser | revoke, new owner token |
| Home mode, "everyone" | host request only (`mode:49`) | one network | off, other router, new owner token (`mode:266`) |
| Device history | host request only (`home:70`) | one network, one version of the warning | off, delete, new kinds of values |
| Sweep in another network | host request only (`home:12,351`) | one network | off |
| Console pairing with `view`, `control`, `load` | `sudo` on the meter (`con:99`) | one console | `leave`, `forget`, new owner token, 90 days (`con:119`) |
| One load test | the console, one permit (`load:194-200`) | one test, 60 s | after use |
| HTTP probe, public address test | the config file | the servers in it | the key is removed |

### 2.4 Order and shared code

| # | Sev | Conflict and evidence | Proposal | Task |
|---|---|---|---|---|
| K9 | C | **Collectors share files.** Each adds a kind in `lw-model/src/model.rs`, a rule in `evidence/redact/` and `guest_view/` (split by group in 0870), fixtures and bindings (`lan:356`). All 120 pairs of the 16 tasks with a list overlap. The briefs of 0642, 0643, 0649, 0650 and 0667 own `crates/lw-run/src/**`, so they block even more | 0750 and 0751 first (#8). Then name a closed list of **registration files**: the event list, the redaction list, the guest list, `lib.rs` module lines, compat lists, bindings, `CHANGELOG.md`, `LIMITS.md`. Two collectors may run together when only these are common. The second one to merge rebases and generates again. Narrow the five briefs | 0750; the briefs |
| K17 | C | **0678 and 0679 own `lw-sense/**`, `lw-run/src/**`, `lw-check/src/**`.** 0757 owns `lw-sense/**` without `probe/`. Each of them blocks every collector | 0757 and 0679: new files for macOS and the module lines. 0678 must gate about 50 Linux tests, so it runs with no collector beside it | 0757, 0678, 0679 |
| K18 | C | **F16 needs F15.** `load:210,331`: 0717 to 0720 come before the first command. Both are accepted (F15: owner 2026-12-23), so this is only an order now | `depends` holds it: 0708 waits for 0717, 0711 for 0720 | 0708 to 0715 |
| K19 | C | **0686 waits for all of 0221.** Its header has `depends: 0221`; its text says "only step E3". 0221 needs a really bad cable (#4) | E3 becomes its own task | 0221, 0686 |
| K20 | **A** | **0600 still asks for removed work.** Its "Done when" has the blind M7, `t_vpn`, `t_on_battery`, `t_antenna_imbalance` and `f_cgnat` (lines 31, 32, 36, 41). `fi:372,373,429,430` removes them, because M7 is false | Delete these items. A worker follows the boxes, not the text above them | 0600 |
| K21 | C | **Three tasks need a recording of the lab host, but it is a CI host now.** 0755 (7 days), 0672 (one day of test N), 0644 (7 days of host delay) | One window of 7 days after the last Linux collector gives all three. Test N stays off by default until then. The day before a wave of CI jobs is not usable | 0755, 0672, 0644 |
| K22 | C | **Root or own user on a Mac.** The recommendation needs test MT5 (`platform-facts.md:151-154`), and no task has MT5. If it fails, root is the fallback, and a web server then runs as root | MT5 is the first step of 0678, with a stop point | 0678 |
| K23 | B | **The lab and the analysis change the same words.** 0740 stops at an unknown word; 0655, 0656 and 0659 add words. 0746 (truth) and 0657 (sentences) are different tests, so no conflict there (`lab:268`) | The first report comes before the analysis tasks: it is the zero line. Each task that adds a word also changes `scenarios.json` | 0745, 0655, 0656, 0659 |
| K24 | B | **`ethernet` and 0221 name different fields.** 0221: `HostSample.nic`. The accepted spec: `common_max_mbps`, `eee_active` on the link counters (`ethernet-telemetry.md:69-70`) | The spec wins; correct the box | 0221 |
| K25 | B | **Rows without an owner.** Kind of NAT (V55) and Bluetooth bytes (V40b) have no task. V72 and V82: the inventory named 0678, task 0757 has them (the inventory names 0757 now) | 0757 owns V72 and V82. V55 and V40b: "not planned", with the reason | inventory |

**No conflict found:** 0664 against F15. The mark of `calibrate --pair` needs no open port (`measurer-quality.md:25`), and `load:304` keeps that. The console can start both sides later; that is not planned here.

## 3. Conflicts between open tasks

This section holds only conflicts. The order of work and the number of workers are in section 3 of [HANDOFF.md](../../HANDOFF.md).
`depends` in the task files wins. The files are compared by the lists "Files you own" of 2026-12-25; 0632, 0643, 0651 and 0703 have no list.
Common registration files (K9) are no conflict: the second task to merge generates them again.

### 3.1 The same files: not at the same time

| Tasks | Common files |
|---|---|
| 0678, 0679, 0757 against each open collector | `crates/lw-sense/**`; 0678 and 0679 also `crates/lw-run/src/**` and `crates/lw-check/src/**` (K17) |
| 0689, 0760 against each open collector that changes a task of the run | `crates/lw-run/src/**` |
| 0669, 0672, 0688, 0756, 0844 | `crates/lw-sense/src/probe/` |
| 0670, 0671, 0692 | `crates/lw-sense/src/rtnl_events/` |
| 0670, 0682 | `crates/lw-sense/src/lease.rs` |
| 0673, 0847 | the Wi-Fi reader and `crates/lw-run/src/wifi_tasks.rs` |
| 0686, 0762 | the run counters (`run_counters.rs` of `lw-model`; `counters_task.rs`) |
| 0686, 0762 | `crates/lw-sense/src/genl/`; 0651 needs the same generic netlink reader (section 4, row 10) |
| 0674, 0688 | `crates/lw-sense/src/managers/` |
| 0678, 0679, 0689, 0760, 0761 | `session_choice.rs`, `next_start.rs`, `target_watch.rs` of `lw-run` |

### 3.2 The same subject: one must know the other

| Tasks | Conflict | Rule |
|---|---|---|
| 0760 with 0663, 0672, 0675, 0694, 0710 | each sends its own heavy traffic (K5) | 0760 first. 0694 has no `depends` on it: without 0760 it takes the flag of today |
| 0761 with 0678, 0710, 0719, 0724 | "the same network" (K1) | they use the rule of 0761 |
| 0763 with 0670, 0673, 0682 | a new private value can reach the pack (K15) | 0763 first |
| 0682 with 0692 | two readers of the neighbour table (K8) | 0682 counts from the reader of 0692 |
| 0703 with 0632 | an unread link needs one answer before a platform writes the set | 0703 first |
| 0740, 0745 with 0655, 0656, 0659 | the lab stops at an unknown word (K23) | a task that adds a word also changes `scenarios.json` |
| 0644, 0672, 0755 | each needs a recording, and the lab host is a CI host now (K21) | one window of 7 days for all three |
| 0600 with 0656, 0659 | they change the same attribution | step 1 of 0600, then 0656, 0659, then the other steps ([feature-interaction.md](feature-interaction.md)) |

## 4. Stop, merge, make smaller

| # | What | Proposal | Reason |
|---|---|---|---|
| 1 | 0709 waits for 0684 | **Drop this dependency.** `core_max_pct` is "not read" until 0684 is there. 0713 waits for 0684 instead: its run with a slow device needs the value | The design already has "not read" for this field, and 0709 has a test for it. The first load test loses four tasks (0667, 0677, 0683, 0684), but not the final limits |
| 2 | 0726 one speed test for the home | **Drop** | Two devices meet in about 0.1 % of the cases (`con:195`). A wrong choice of the meter costs more than it saves |
| 3 | 0716 two trials by hand | **Drop** | No task waits for it |
| 4 | 0747, 0748 | **Do not plan** until 0745 shows an open question | `lab` says "not now" for level (d). A blocked file in the list still costs reading time |
| 5 | 0675 HTTP probe | **Last collector, or drop** | Off by default, needs a URL from the user, and 0674 gives the portal sign without traffic. Few people will ever have data from it |
| 6 | 0725 fetch | **After** 0721 and 0722 | A copy of a folder works today. It brings K13 and a parser for foreign files |
| 7 | 0727 notice | Only when a home has three devices | Its spec says the same |
| 8 | 0695 names and maker | **Make smaller**: the label that a person types first; reverse DNS and maker later | The label is "always right" (`home:105`). Reverse DNS is new traffic with a new privacy text |
| 9 | 0686 | **Split**: heat and power first (V46 to V49), then cable and bus | It has more than 10 rows and two extra branches from 0653. It is not size `m` |
| 10 | 0651 and the netlink socket of 0221 | Build the socket one time, in E3 | Both need a generic reader; two are one too many |
| 11 | 0559 airtime in monitor mode | **Drop** as a product function | It takes the Wi-Fi adapter away from the measurement (guess; the spec does not exist) |
| 12 | F17 and F19 | Start only 0660 and 0637 before the recording window | The limits of the others need real data; without them the work is done two times |

**Against the present plan, in one sentence.** The list of collectors grows faster than the number of rules that can read them: 0755 must name the first reader of each new event, and a collector with no reader after the analysis is a candidate to remove.

## 5. The context questions

| Question | Answer over all features | Gap |
|---|---|---|
| Is each signal calibrated? | F17 covers the radio, clock and host delay. The new counters of F8 are raw and carry no limit, which is right for collection | Limits of F16 are estimates until 0713. Busy time and counters differ between drivers: no rule may read them before 0660 |
| No data? | `reader_state` for a reader, `Signal` for a platform (K6). Never 0 | 0642 and 0643 have no `reader_state` line in their task. Old sessions have no event: "not read", never "on" |
| A change after a calibration? | New adapter, driver, kernel, band or access point end an offset (`measurer-quality.md:26`) | A new router ends "usual here", the yes of F14 (it asks again) and home mode. The console keeps the pairing; that is right. The remembered roles of the load test (`con:177`) have no end: they should end with a new network |
| Load on the computer and the line? | Each collector task must report the time of a read and the bytes per day | **Nobody adds them up.** Add one table to 0755: all collectors together, CPU and MB per day. A Raspberry Pi waits for #4 (0601) |
| Privacy? | K3, K12, K13, K15, K16. Counts go to guests, values never | A copied session (0725) holds the router MAC and the Wi-Fi name of the other device. It must follow the same rule in the pack as an own session |

## 6. Not checked

- No build, test, lab run or measurement. Statements about the code come from reading the named lines at c8573595.
- K1 on a real Mac: read in the code and in `platform-maximum.md`, not run. The number of homes with equal private addresses is not known.
- K8: the effect of the sweep on the counters is a guess.
- The file lists of the tasks without a "Files you own" line are guesses. The script compares paths, not content, so a changed function that another crate uses is not found.
- Small tasks of F21 and cells 131 to 351 of the inventory were not compared one by one.
- Windows: only the state of the tasks. No conflict was searched there, because no Windows task can start.
