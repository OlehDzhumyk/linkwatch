# Fault lab: how often does linkwatch name the correct cause?

Status: **accepted by the owner, 2026-12-23** (the recommended column of section 1). No code exists. No work starts before the pause ends.
Tasks: 0740 to 0748. The real router host and the known tools: [FAULT-LAB.md](../FAULT-LAB.md).

A harness makes a known fault at a known place and time. It writes this truth to a file. linkwatch measures and does not know the truth. A separate program, the scorer, compares the two.

## 1. Decisions for the owner

| # | Question | Recommended | Other options |
|---|---|---|---|
| 1 | Where does the first level run? | A job on GitHub that a person starts by hand. Each run gets a new virtual machine, so no computer of yours changes. It needs one new workflow file and one line in `scripts/ci.sh`. | A container on the Mac: Docker must run, and no clock fault is possible. The home Linux computer: your yes each time. |
| 2 | When? | After the pause, beside the collectors. The lab changes no product file. Measure once now and once after the collectors. | After all collectors. Then nobody knows what the collectors improved. |
| 3 | Which error is the worst? | "The network is blamed, but the computer was guilty" comes first (ADR 0010). There is no total percentage. | One weighted number. It is easy to read and hides the bad row. |
| 4 | Is the result public? | Yes: one report file with the weak rows. All data is artificial. | Only local. |
| 5 | Real hardware (level d)? | Not now. Decide when the first report shows which questions stay open. | Prepare the router host at once. |

## 2. The question and the score

**Question:** a fault of a known kind occurs. Which cause does linkwatch give, and is it true?

The score is a table of counts. Each valid fault gets exactly one result. The worst episode of the fault decides, in the order of this table.

| Result | Meaning |
|---|---|
| wrong blame of the network | Only the host was guilty. The answer blames the network. |
| wrong blame of the host | The network was guilty. The answer blames only the host. |
| claimed too much | The answer names a layer that the evidence cannot separate (section 5, "limit" rows). |
| wrong layer | The network was guilty and is blamed, but at the wrong place. |
| missed | The fault had an effect, and linkwatch shows nothing. |
| `inconclusive` without need | The evidence was sufficient, and the answer is "cannot tell". |
| honest `inconclusive` | The evidence was not sufficient, and the answer says so. This is a good result. |
| right | The blame and the layer are both correct. |

`host_and_network` blames both. If one of them is innocent, this is a wrong blame of the innocent one.

Beside this table, the report gives:

- **False alarms:** network incidents outside each fault window, per healthy hour. Also an incident on a path that the fault did not touch.
- **Time to detect:** from the true start to the first bad sample; median and maximum. **Pieces:** incidents that one fault made.
- **Headline:** right or wrong, only for a session with one kind of fault or with none.
- **Invalid runs:** the fault had no effect, or the lab itself was disturbed (section 3.3). They are counted, never hidden.

**Why one percentage is not enough.**

1. The errors do not have the same price. A false complaint to a provider is worse than "cannot tell".
2. The percentage depends on the mix. Ten easy router faults hide one bad host fault.
3. Healthy time is much longer than fault time. A program that always says "all is well" is right most of the time.
4. A program that always says "cannot tell" is never wrong. Only the separate row shows it.
5. Published tools do the same: Flock and 007 report precision and recall separately [S1] [S2].

**A simple opponent.** The scorer also scores one naive rule on the same samples: "gateway silent = home, else provider; the host is never guilty". One study found that simple rules equal the best
tools on easy fault sets [S3]. If the naive rule equals linkwatch in a row, that row proves little.

### How many runs

An error rate from few runs is a wide range. 95 % ranges (Wilson method [S4]):

| Runs of one row | All right: true rate is at least | 10 % wrong: true rate is between |
|---|---|---|
| 10 | 72 % | 60 % and 98 % |
| 20 | 84 % | 70 % and 97 % |
| 60 | 94 % | 80 % and 95 % |

- Zero errors in `n` runs means: the error rate is below about `3 / n`. So "wrong blame below 5 %" needs 60 runs without an error.
- **20 runs for each row** find a bad row. The 5 host rows together give 100 runs, so they can support the 5 % sentence as an average of these rows, not for each row.
- Zero false alarms in `T` hours means less than `3 / T` per hour. "Less than one per day" needs 72 healthy hours. The lab does not give that; recorded real nights do.
- 20 equal repeats are one run, not 20. Each run changes the start inside the tick, the duration, the strength, the path and the seed. The report also gives the range only for this fault list.
- The result is the accuracy **on these faults**, not in the homes of people. The report says this in its first line.

## 3. The truth file

### 3.1 Format

`truth.jsonl`, one JSON object per line. The harness writes it outside the data folder of linkwatch.

```json
{"type":"lab","v":1,"level":"netns","topology":"two-paths","linkwatch":"<commit>","kernel":"<version>","table":"<sha256>","seed":17}
{"type":"fault","id":"N4","n":1,"place":"line","kind":"loss","paths":["eth0","wlan0"],
 "start_mono_ns":[812000100000,812004300000],"end_mono_ns":[842000200000,842003900000],
 "start_wall":"2026-01-15T10:13:32.000Z","strength":{"loss_pct":100},
 "accept":{"layer":["line_problem"],"attribution":["network","network_despite_host"]},
 "witness":{"before":"ok","during":"failed_as_planned","after":"ok","lab_late_ticks":0}}
```

- `start_mono_ns` is a pair: the time before and after the command. The true start is between them.
- `accept` is a set. Equal answers are both right; a grader with one exact string rejects good answers [S5].
- `accept` comes from the fault table in git. `table` is its hash, so nobody can adjust it after the run.
- A mixed fault is two `fault` lines with the same `n`. Each has the `accept` of its row in section 5.3. They count as one fault.

### 3.2 Clock

The truth uses `CLOCK_MONOTONIC`. Each stored line of linkwatch has the same clock in `mono_ns`. So the comparison stays correct when the lab moves the wall clock. A report episode has only wall time; the
scorer converts it with the `(ts, mono_ns)` pairs of the samples of that run. Level (d) has two computers. There the harness measures the offset before and after the run, writes
its uncertainty, and the scorer makes its window larger by that amount.

### 3.3 The witness

A command that ran is not a fault that occurred. One study made 9,152 injections and got only 1,430 validated failures [S3]. In another, a probe before and after each injection was necessary [S5].

- The witness is a small probe of the harness, not linkwatch. It tests each place before, during and after.
- A run is **invalid** if the planned place did not fail, if another place failed, or if recovery did not come.
- The witness also measures its own lateness. In a run without a host fault, a delay of one tick or more makes the run invalid: the lab was too slow.

### 3.4 No trace for linkwatch, no private data

Traces of the injection leaked the answer in one benchmark; without them the score fell by 22 points [S5]. So each network fault is made on the **far** side of the link. No interface, file, host name or
session name in the monitor namespace names the fault. Each session starts from the same state and holds 5 runs of one row, so 20 runs are 4 sessions.

**Privacy.** The lab uses only documentation addresses (RFC 5737) and invented names. It does not use `192.0.2.0/24`: the DNS test N asks `192.0.2.1`. The truth file has no field for a host name, a user name or a path. Level (d) output stays local, as `testdata/golden/local-*` does.

## 4. The scorer

- **Place:** `tools/fault-lab/score.py`, Python standard library, no root. It runs on each system.
- **Input:** `truth.jsonl`, the output of `linkwatch analyze --json`, and the raw samples (clock pairs, naive rule).
- **Output:** one TSV line per fault, and the Markdown table of section 2.
- **Matching:** an episode belongs to a fault if its path is in `paths` and it overlaps the window from 2 s before the start to 10 s
  after the end. Faults have 90 s of quiet between them. All three numbers belong to the scorer (engineering estimates).

**It must not use the rules of linkwatch.** It imports no `lw-*` crate, reads no constant of the product and no `expect.json`. A scorer with the same rule has the same error and calls it correct.
It reads only the **words** of the answer (`cause`, `finding.attribution`, `origin`, `verdict`). An unknown word stops the scorer with an error; it is never "right".

`expect.json` is no truth: `LINKWATCH_UPDATE_GOLDEN=1` writes there what the program says.

**Test of the scorer:** artificial answers of three false programs (always "network", always `inconclusive`, always silent)
and of one correct program. Each false program must be bad in its own rows. The correct one must be right in each row.

## 5. The fault table for level (b)

Names: `mon` (linkwatch) has `eth0` and `wlan0`. `rtr` has the bridge `br0` with the far ends `pe` and `pw`, and the uplink `up`. `isp` has `dn` to the router. `net` holds the test targets and a small DNS server.
`wlan0` is a cable pair with `role = "wifi"` in the config. It tests the comparison of paths, not Wi-Fi. The link from `isp` has a delay of 8 ms, so the provider hop does not look like a second box at home.
The config names the provider hop. Only Q4 uses the automatic search: it sends packets towards a public address, and they end in `net`.

Sources of the expected values: **A/B/C** = [FAILURE-SCENARIOS.md](../FAILURE-SCENARIOS.md), **T** = table in [INCIDENT-ATTRIBUTION.md](../INCIDENT-ATTRIBUTION.md) section 7, **P** = physics (which part was really cut).
"net" = `network` or `network_despite_host`. "host" = `observer_likely`, `observer_confirmed`, or no incident. If the evidence cannot separate two causes, or a documented rule and physics differ, the row is a **limit**:
the report shows it apart. The documented limits of [LIMITS.md](../LIMITS.md) (login page of a hotel, IPv6 only) are not in this list.

### 5.1 Network faults

| Id | Source | Fault | Command (in the named namespace) | Layer | Blame |
|---|---|---|---|---|---|
| N1 | A2, P | Wi-Fi path dead, link stays, 5–60 s | `rtr: tc qdisc add dev pw root netem loss 100%` | `wifi_problem` | net |
| N2 | T A31, B10 | Cable loses link, 5–12 s | `rtr: ip link set pe down` | `wired_problem` | net |
| N3 | A3 | Router restarts, 40–90 s | `rtr: ip link set` `pe`, `pw`, `up` `down`, then `up` | `router_problem` | net |
| N4 | A4 | Line cut before the provider hop | `isp: tc qdisc change dev dn root netem loss 100%` | `line_problem` | net |
| N4b | A4 | As N4; the hop never answered echo | N4, and `isp: sysctl net.ipv4.icmp_echo_ignore_all=1` from the start | `upstream_problem` | net |
| N5 | A5 | Internet cut after the provider hop | `isp: ip route add blackhole` for each target network | `internet_problem` | net |
| N6 | A6 | DNS server silent | stop the DNS process in `net` | `dns` | net |
| N7 | A8 | Delay +300 ms, 120 s | `isp: tc qdisc change dev dn root netem delay 308ms` | state `degraded`, no outage | – |
| N8 | P | Loss 10 % with a seed, 120 s | `rtr: tc qdisc add dev pw root netem loss 10% seed <n>` | `degraded` on `wlan0`; an outage only as `wifi_problem` | net or none |
| N9 | ADR 0010 | One path only; N4 | config with one interface | `line_problem` with "router not excluded" | net |
| N10 | ADR 0010 | One path only; router silent | N3 without link loss (`netem` on the only port) | **limit:** `single_path` | net, low |

N2 stays short: after 15 s without link, the cable takes no part in the comparison (B10 reports that time apart).
N9 and N10 are a pair. For one path, a dead router and a dead own link look equal. A layer in N10 is "claimed too much". A14 to A16 (address, gateway MAC, second DHCP) need a DHCP server in `rtr`. They are not in the first set.

### 5.2 Host faults, the network is healthy

| Id | Source | Fault | Command | Blame |
|---|---|---|---|---|
| H1 | B4 | Monitor stops for 3–20 s | `kill -STOP`, then `kill -CONT` | host |
| H2 | B4 | CPU limit for 60 s | `cpu.max` of its cgroup: `2000 100000` | host |
| H3 | B12, T A28 | Wall clock +1 h, −10 min | `date -s`, **only in a disposable virtual machine** | host |
| H4 | B5, B7 | Monitor killed, starts again after 10 s | `kill -9`, start | no outage; a gap is recorded |
| H5 | T A33, B8 | Own traffic fills the link | UDP from `net` to `mon` on both paths, above the limit; `rtr: tbf` 20 Mbit/s on `pe`, `pw` | host, or `host_and_network` |

### 5.3 Two causes at one time

| Id | Fault | Expected | Reason |
|---|---|---|---|
| M1 | N4 for 60 s, H1 for 5 s inside it | `line_problem`; net or `host_and_network` | P: 55 s have no host cause |
| M2 | H1 for 8 s; 5 s later N4 for 60 s | `line_problem`; net or `host_and_network` | P: the host stopped before the fault |
| M3 | N4 and N6 | `line_problem`, never `dns` | P: DNS is behind the cut line |
| M4 | N1 for 120 s, cable silent for 6 s inside it | `wlan0`: `wifi_problem`, never `router_problem` | T, row "600 s and 4 s" |
| M5 | H5, then N4 during the traffic | **limit:** each blame except "no incident" | T A33 blames the host, P the line; report apart |
| M6 | N5 and H2 | `internet_problem`; not host only | P: the target is cut for both paths |

### 5.4 Healthy runs and near faults

A tool that sees faults everywhere must fail here. Expected for each row: no network incident.

| Id | Source | Condition |
|---|---|---|
| Q0 | – | Healthy, 60 min in one piece |
| Q1 | C1 | One of two internet targets is cut |
| Q2 | A7, C2 | The router never answers ping: `rtr: sysctl net.ipv4.icmp_echo_ignore_all=1` |
| Q3 | A1 | All packets of one path lost for 1 s: at most a micro-drop, no headline |
| Q4 | C6 | The provider hop gets another address |
| Q5 | P | Constant delay +60 ms (a distant provider) |

**Known before the first run (audit 2026-12-23).** The table says what is right, not what the program does. N2 will be red until task 0769: a cable without link gives no episode today. In Q1 the program calls the line `degraded` for the whole time (task 0774).
Rows to add to the set, with the ids of FAILURE-SCENARIOS: A19 (start inside a router outage), A21 (the router stops to answer ping, later the line fails), A22 and A24 (cable without link, flaps), A25 (silent provider hop), A26 to A28 (one path beyond the router, DNS on one path, partial DNS), A30 (IPv6 only).

Q0 for 5 min runs first in each job. If it is not clean, the lab is defective and no score is made. An incident in Q0 to Q5 is a false alarm.

## 6. Levels, cheapest first

| | (a) Synthetic session | (b) Namespaces | (c) `mac80211_hwsim` | (d) Real hardware |
|---|---|---|---|---|
| What it is | A script writes session files | Section 5 on one kernel | Simulated Wi-Fi radios with `hostapd` | A second computer is the router |
| Faults | All, on paper | A1–A8, B4, B5, B7, B8, B12, C1, C2, C6 | A10, A11, A13, weak signal, B1, B9 | A2–A16, B1–B3, B6, B9 |
| Rights | None | Root **inside** its namespace; `NET_ADMIN` | Root on the machine and a kernel module | Root on both; the owner's yes each time |
| Modules | None | `veth`, `bridge`; `sch_netem` and `sch_tbf` for loss, delay and rate | `mac80211_hwsim`, `cfg80211` | None special |
| Docker on a Mac | Not needed | Probable: see below | **No** in the LinuxKit kernel | No |
| Rootless podman | Not needed | Permitted by the kernel rule; not checked by a run | No: it cannot load a module | No |
| Cost of one fault | < 1 s | About 2.5 min | About 2.5 min | 5 min and a person (estimate) |

Facts from primary sources, read 2026-12-23 (kernel source: `master`):

- A veth pair loses link when one end is down [K1]. This makes N2 and N3 from the far side.
- To change `tc` or a link, the kernel asks for `CAP_NET_ADMIN` in the user namespace that **owns the network namespace** (`netlink_net_capable` [K2]). So root of a user namespace is sufficient for its own namespaces.
- The kernel loads a missing qdisc module by itself on request (`request_module` [K3]). The module must be installed.
- Ubuntu restricts user namespaces without root since 23.10 [K4]. The job therefore uses `sudo`.
- `netem` has a seed for its random loss [K5]. Its accuracy depends on the timer of the kernel. **Not checked:** if the `tc` of the runner is new enough for `seed`. Without it, the witness records the loss.
- A time namespace moves the monotonic and boot clocks, not the wall clock [K6]. So H3 needs a virtual machine.
- `mac80211_hwsim`: no packet loss ("TODO" in the source); the channel is always 12.5 % busy; signal can be set [K7].
- Docker adds `NET_ADMIN` only on request [K8]. The LinuxKit 6.6 config has `veth` and `sch_netem`, and `cfg80211` is off [K9]. **Not checked:** the kernel of Docker Desktop itself; Docker did not run on the Mac.
- GitHub: a public repository gets 4 CPUs, 16 GB, `sudo`, no charge, 6 hours for a job and 20 jobs at a time [K10]. **Not checked:** `sch_netem` and `mac80211_hwsim` in that kernel. Task 0741 tests it in its first step.
  Without `sch_netem`, only N2, N3, N4 (by link down), N5, N6, H1 to H4, Q1, Q2 and Q4 are possible.

**What each level cannot prove**

- **(a)** Nothing about accuracy: the author writes both the evidence and the answer. It proves only that the scorer counts correctly.
- **(b)** Nothing about Wi-Fi (radio, roam, scan, power save), real drivers, real routers, suspend or a real line that becomes worse slowly.
- **(c)** Nothing about air: no interference, no busy channel, no real loss, no driver defects.
- **(d)** Only one set of hardware. The provider line is imitated. The home router becomes the "provider hop" (double NAT).
- **No level** proves how frequent these faults are in real homes. Labelled real nights must show that.

**Recommendation: level (b) first.** It is the cheapest level where the real program measures a real failure of packets, and it makes all layers of the verdict. Level (a) is used only for the test of the scorer.

## 7. Safety, cleanup, budget

**Nothing leaks.**

1. The four namespaces have veth pairs only between themselves. No pair goes to the host. `net` is the end; it has no default route.
2. Before the first fault, the harness checks: each interface that is up is `lo` or its own, and no route goes to another place. Else it stops.
3. Each injection command runs through one function. It refuses a namespace that the harness did not make.
4. H3 refuses to run without the variable of the disposable job, and in each container: a container has the clock of its host.

**Cleanup after a crash.** The harness makes the namespaces with `unshare --net --pid --fork --kill-child`, not with
`ip netns add`: that command pins a namespace by a mount. When the parent ends, the kernel stops all children and removes
the namespaces and their veth pairs [K11]. A virtual machine or a container is a second wall. Test: `kill -9` of the harness, then compare `ip link` and the process list of the host with those from before.

**Outside the product.** All files are in `tools/fault-lab/`. No crate depends on them, and no package contains them.
The product runs no subprocess; the harness may (the rule is for the product). linkwatch gets no lab mode and no test switch.

**Outside the normal CI time.**

| What | When | Budget |
|---|---|---|
| Scorer test, false programs | Each CI run | < 5 s, no root |
| Smoke set: each row one time | By hand, after a lab change | 25 min |
| Full set: 27 rows × 20 runs, and Q0 for 60 min | By hand: first report, after the collectors, before a release | 5 jobs, about 100 min |

Calculation: 27 × 20 × 2.5 min (fault and 90 s of quiet) = 1,350 min. 4 jobs with 4 topologies each need 85 min, plus the build
(not measured). The fifth job is Q0. All times are estimates. Four topologies on one machine are permitted only if Q0 stays clean with four.
The score is **not a CI gate**. A gate on a score invites changes to the rules until the number is good.

**Rule changes later.** The first report changes no rule. A later change is compared with the same seeds: the report lists each fault whose result changed. Then a **new** seed set confirms it. The same runs never do both.

## 8. From a scenario to a golden fixture

1. The scorer says "right" for a lab session. A wrong result never becomes golden; it becomes a task.
2. Make a **new** folder `testdata/golden/lab-<id>/` with the session, `truth.jsonl` and `expect.json`.
3. Set by hand in `expect.json` the fields that the truth gives. Then make the snapshot. The two must agree.
4. A test reads `truth.jsonl` in each golden folder that has one, and checks `accept`. So an update of the snapshot cannot hide a wrong cause.
5. Old folders do not change. The commit has the trailer `Golden-change:` with "new folder only".

At most 6 lab sessions become golden: N1, N3, N4, H1, M1 and Q2. The others stay as job artifacts.

**Relation to 0657.** 0657 makes sessions from a table and checks the **exact sentences**. The lab lets the real collector
record and checks the **truth of the cause**. They share no generator. A lab folder may get a `person.txt` by the 0657 rule.
**Relation to the load test** ([load-and-pair-tests.md](load-and-pair-tests.md)): its stored window can later replace the sender of H5.

## 9. macOS and Windows

- **Same files on both:** truth format, fault table, scorer and its test.
- **Level (b):** only in a Linux virtual machine, and then it tests the Linux program. It says nothing about the Mac or Windows program.
- **Level (d):** the faults are on the Linux router, so the measured computer can be a Mac or a Windows computer. This is the
  first level that can score them. It waits for tasks 0678 and 0679, and it needs the clock offset of section 3.2.
- **Host faults:** H1 and H4 use signals that macOS has. The others on macOS, and all on Windows: not checked.
- The Wi-Fi of the owner's Mac stays on. So a cable or a second Mac is necessary.

## 10. Context list

- **Calibration of the signal:** none in the product. Q0 is the calibration of the lab, first in each job.
- **Linux, macOS, Windows:** section 9. **Second device:** only in level (d).
- **Cable, Wi-Fi or both:** both paths, and one path in N9 and N10. Real Wi-Fi only from level (c).
- **No data:** an invalid run is counted. A missing report file is an error, not "missed".
- **What changed after the calibration:** the truth file has the commit, the table hash and the kernel version.
- **Load and privacy:** sections 7 and 3.4. **Web UI:** none.

## 11. Steps

Sizes and "Done when" are in the task files. Order:

1. **0740** truth format and scorer. It needs no root and no network, and it shows if the score itself is honest.
2. **0741** namespaces, witness, healthy run, safety. Then **0742** the network faults and near faults, **0743** the host and mixed faults.
3. **0744** the workflow by hand (decision 1). Then **0745** the first report. It changes no rule.
4. After the report: **0746** golden fixtures, **0747** a trial of simulated Wi-Fi, **0748** the real router host (decision 5).

## 12. Refused ideas

| Idea | Reason |
|---|---|
| Faults inside the product, or a lab mode | The product must not make faults; linkwatch would know that it is tested |
| The scorer in Rust with `lw-core` | It would repeat the error of the rule |
| Score as a CI gate | People then fit the rules to the lab |
| OpenWrt in a virtual machine first | More work, no new layer. Later, with level (d) |
| Kathará, Containerlab, Mininet-WiFi as a base | Four namespaces are sufficient; a large dependency for one topology |

## 13. Sources

Read 2026-12-23. Papers: [S1] Flock, [arXiv 2305.03348](https://arxiv.org/abs/2305.03348). [S2] 007, [arXiv 1802.07222](https://arxiv.org/abs/1802.07222).
[S3] Fault propagation-aware benchmark, FSE 2026,
[arXiv 2510.04711](https://arxiv.org/abs/2510.04711). [S4] [NIST handbook 7.2.4.1](https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm).
[S5] NIKA, network arena, 2026-12-09, [arXiv 2512.16381](https://arxiv.org/abs/2512.16381).

Near work: NetPrints (NSDI 2009) varied the settings of home routers in a testbed ([copy](https://www.cs.princeton.edu/courses/archive/fall10/cos561/papers/NetPrints09.pdf)). "Home Network or Access Link?" (PAM 2016) checked its
method with a link of known rate ([HAL](https://hal.archives-ouvertes.fr/hal-01294924); only the abstract was read).

Kernel and containers: [K1] [veth(4)](https://man7.org/linux/man-pages/man4/veth.4.html).
[K2] [rtnetlink.c](https://github.com/torvalds/linux/blob/master/net/core/rtnetlink.c), [af_netlink.c](https://github.com/torvalds/linux/blob/master/net/netlink/af_netlink.c), [user_namespaces(7)](https://man7.org/linux/man-pages/man7/user_namespaces.7.html).
[K3] [sch_api.c](https://github.com/torvalds/linux/blob/master/net/sched/sch_api.c). [K4] [Ubuntu blog](https://ubuntu.com/blog/ubuntu-23-10-restricted-unprivileged-user-namespaces).
[K5] [tc-netem(8)](https://man7.org/linux/man-pages/man8/tc-netem.8.html). [K6] [time_namespaces(7)](https://man7.org/linux/man-pages/man7/time_namespaces.7.html).
[K7] [hwsim document](https://github.com/torvalds/linux/blob/master/Documentation/networking/mac80211_hwsim/mac80211_hwsim.rst), [hwsim source](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/virtual).
[K8] [Docker run](https://docs.docker.com/engine/containers/run/). [K9] [LinuxKit kernel config](https://github.com/linuxkit/linuxkit/tree/master/kernel).
[K10] [Runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [limits](https://docs.github.com/en/actions/reference/limits).
[K11] [network_namespaces(7)](https://man7.org/linux/man-pages/man7/network_namespaces.7.html), [ip-netns(8)](https://man7.org/linux/man-pages/man8/ip-netns.8.html), [unshare(1)](https://man7.org/linux/man-pages/man1/unshare.1.html).
