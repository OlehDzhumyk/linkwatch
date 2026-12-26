# Concept: how to analyse all the data that linkwatch will collect

**Decision of the owner, 2026-12-26: yes to the five questions of section 10, with the recommended answers.**
To build now: the preparation P1 to P8 (tasks 0669, 0688, 0755, 0760, 0861 to 0864). On 2026-12-26 only 0864 is built.
After the collectors: one function "observed or not, and why" (0865), then the judge for the 10 host suspects (0866).
The table itself is not decided: 0866 starts on paper and has a stop point. P9 waits.
The rest of this file is the proposal as it was written. Nothing in it was measured.

Report for the brief `analysis-concept`. Written 2026-12-26. Base: local master of 2026-12-26 (tasks 0684 and 0856 merged). Design only: no code, no commit, no build, no run.

Terms of this report. **Fact**: one stored value or event with its time. **Part**: a thing that can fail. **Fault**: one part with one way to fail. **Candidate**: a fault that the evidence did not exclude. **Group**: the candidates that the evidence cannot separate. **Row**: one line of the evidence table. **Judge**: the one function that reads the rows. **Observed**: a reader was on and could see the signal in this time.

## 1. The answer on one page

**Is it possible?** Yes, for one part of the analysis, and with a limit.

1. It is possible for the judgement of one incident: who is guilty, which part, how sure, what is not known.
2. It is not possible to remove the knowledge of a person. Each signal that judges needs one row, and a person writes it.
3. The gain is the price of a signal. Today a new judging signal changes about 6 places: a field of `IncidentFacts`, `stages/facts.rs`, an enum value, a branch in `attribution/candidates.rs`, an arm of `contradicts` in `attribution/network.rs`, a line of the M18 table. With the design it is one row, and the judge does not change.
4. The method is old and known: diagnosis by exclusion with a fault table (section 3). It needs no labels and no training. It works with one incident.
5. The design is not new for this project. The suspects of `candidates.rs` are a table in code. The four kinds of evidence of `feature-interaction.md` section 2 are its columns. The design gives the same form to the network evidence and to the missing signals.

**The design (A): evidence table and one judge.**

1. A catalogue has one row for each stored value: scope, unit, base, period, the form of "not read", the reader, the platforms.
2. An evidence table has one row for each signal that judges. The row says: which fault, which kind (act, witness, condition, symptom), for how long, in which family.
3. One judge excludes faults with witnesses, supports faults with acts, and keeps a fault open when its family was not observed.
4. The judge names a part only when the other candidates are excluded. It never names a part because that part is the smallest explanation.
5. A second layer compares each signal with its usual level in this home. It finds patterns that repeat. It never accuses.

**The counts** (sections 2 and 9 name the items).

| Sample | Fits | In part | Does not fit |
|---|---|---|---|
| 21 rules of today | 13 | 4 | 4 |
| 20 closed defects of the task files | 15 | 1 | 4 |
| 16 open analysis tasks | 12 | 0 | 4 |
| 29 pair rules of `feature-interaction.md` section 5 | 20 follow from one row | 5 need one link between two rows | 4 stay code |

**The most important finding.** 6 of the 16 open analysis tasks have one cause: a value that nobody read counts as a value (0629, 0769, 0771, 0775, 0799, 0857). The closed tasks 0541 and 0622 had the same cause. The stored data has at least 8 forms of "not read". So the first thing to build is not the judge. It is one function that answers: "was this signal observed in this time on this path, and if not, why".

**What stays a rule of a person.**

- The list of parts and faults, and the longest time that each fault can explain.
- Each row: the kind, the limit, the time window. No data exists for most limits; they stay estimates with a name.
- The result rule: what is enough to blame the network. It is the order of `feature-interaction.md` section 5.
- The cut of time: ticks to states, states to episodes, episodes to incidents (`classify`, `stages/episodes.rs`). The design does not cover it.
- The sums of a session: the headline, Observer Trust, the patterns. The design does not cover them.
- Each sentence that a person reads.

**What I do not recommend.** A probability model as the judge (design B, section 4.6), a trained classifier, and each method that needs many incidents (section 3).

**How sure I am.**

| Claim | Sure | What would change my mind |
|---|---|---|
| The judgement of one incident fits rows and one judge | 75 % | Step S4 needs more than 3 special cases outside the table |
| One function for "observed" removes the largest class of open defects | 80 % | The collectors keep more than one form of "not read" (preparation P2, P3) |
| A new judging signal costs one row | 70 % for a signal with one meaning; 30 % for a value that differs by driver | The three signals of section 4.5, built for real |
| The layer verdict (`classify::verdict_of`) should become a table too | 40 % | An exhaustive comparison of all inputs gives equal results |
| The second layer finds a useful unknown pattern in one home | 40 % | The first 2 real weeks with all collectors |
| A probability model is wrong for this product | 85 % | 200 or more real incidents with a known cause, from several homes |
| Clean-up without a judge (design C) is sufficient | 35 % | Fewer than 15 new signals ever judge an incident |

## 2. The first concept, and what stage 2 changed

### 2.1 First concept (text of stage 1, not changed)

<!-- first-concept:begin -->
Written on 2026-12-26 after stage 1 only: AGENTS.md, `collection-inventory.md`, `platform-signals.md`, `FAILURE-SCENARIOS.md`, `FAULT-LAB.md` and the record types. I did not read the analysis documents or the analysis code before this text. `platform-signals.md` shows a part of the solution of today (suspects with time limits, masking, rule M18), so I knew that part.

**F1. The kind of problem.** An incident is a set of symptoms. The question is "which part failed". This is diagnosis, not prediction. The parts are few, about 15: the host, each adapter, the air, the cable, the access point, the router, DHCP, the resolver, the access line, the provider, the targets, linkwatch itself, the clock, the disk. The signals are many, about 200. So the knowledge must hang on a part, not on a pair of signals.

**F2. Three tables and one engine.**
- T1, the signal catalogue. One row for each stored value: name, record and field, kind (level, change since the read before, total since an association, event), unit, base (the counter that makes it a share), scope (path, host, router, session), period, how "not read" is stored, privacy class, platforms.
- T2, parts and probes. The list of parts, and for each probe the parts that its packet must pass. This is the matrix of boolean network tomography: an answered probe clears each part on its way; a failed probe says that one part or more on its way failed.
- T3, evidence rows. One row for each indicator. An indicator is a fact about a time window with three values: yes, no, not observed. It comes from one signal or a few (example: "the receive queue of a CPU dropped packets"). The row says which parts it accuses, which parts it clears, which other rows it blinds, how strong it is (proof, strong, weak), and how much time it can explain (reach before, reach after, the longest bad time that it can cover).
- The engine is generic code. For one incident each part is a hypothesis "this part failed". An observed row that clears a part removes its hypothesis. An observed row that accuses a part supports its hypothesis, if its reach covers the bad time. A row that was not observed removes nothing and supports nothing: each hypothesis that it could have decided stays a candidate. The result is the set of candidates that stay, each with its support.
- One result rule, written by a person: the report names a part only if exactly that part stays (or one group of neighbour parts, as "the router or something behind it") and it has support. It accuses the network only if an observed row removed each host hypothesis. Else the answer is "not known", with the candidates and the rows that would decide.

**F3. What the engine gives for free.** Masking and "the platform has no such signal" become one mechanism: not observed. The explanation is the trace of the engine: which row removed which part. The advice "what would change the result" is the list of rows that were not observed and that separate the candidates. The blind hypotheses of a platform are computed from the column "platforms" of T1; nobody writes them by hand.

**F4. What stays the knowledge of a person.** Each row of T3. No algorithm can learn from 10 incidents without labels that "the router answered in a bad tick" clears the radio. The list of parts. The numbers of T3 (limits, reach) are estimates until the fault lab measures them. The texts. My claim is not "no rules". My claim is: the cost is linear in the count of signals, and a new signal needs no change of the rows of other signals.

**F5. A second layer without hypotheses (statistics).** It is for signals with no T3 row, and for faults that no row describes.
- A baseline of this home for each signal: robust quantiles, for each hour of the day when the signal has a daily cycle.
- A mark for each signal and window: low, normal, high or not observed, against its own baseline.
- The fingerprint of an incident: the vector of these marks before, in and after the bad time (Bodik et al. 2010, from memory).
- A case-crossover count (Maclure 1991, from memory): "abnormal in k of n incidents; abnormal in x % of the quiet windows of the same hours". The home is its own control, so no labels are necessary.
- Recurrence: incidents with almost equal fingerprints make a group (a fixed distance limit, a fixed order). The text: "this pattern came 4 times; linkwatch has no name for it; these 5 signals moved each time".
- This layer never accuses. It makes findings, and it shows a person the candidates for new T3 rows.

**F6. Methods that I expect to reject** (to check in stage 2): a Bayesian network with invented numbers; a trained classifier; causal discovery from metrics; PCA and deep anomaly detection. The reasons: no labels, few incidents, a number that nobody can explain to a person.

**F7. How to know that it is right.**
- The fault lab gives the truth. Measure "named a wrong party" for each class of fault.
- Natural experiments give free labels: one path good clears the shared parts; the restart number of the router; a sleep of the host.
- Property tests with no truth: take one signal away, and the result must never be more sure and must never accuse another party. Add a healthy signal, and the result must not change.
- Shadow mode: the engine runs beside the rules of today and reports only the differences, in three classes: more careful, less careful, another party.

**F8. Preparation now in the collectors (first list, to check against the code in stage 2).**
1. One meaning of "absent". I count 8 or more encodings today: `None` as unknown, absent as "did not change", absent as "the driver does not give it", `not_seen` names, `reader_state`, `no_rate`, `NoFacts`, the signal set, `not_seen` and `gap` events of the listeners. The analysis needs one answer for each signal and time: observed, or not observed and why, from stored data only. Gaps that I see: the fields of `HostSample` have no reader state; `throttled` is a `bool`; a probe that is `None` in a sample has no cause; the 10-minute bound of `reader_state`.
2. The time that a value covers: each value needs a start and an end. A total since an association needs the identity of the association.
3. Identities: which internet target failed (0669); the router over runs (the MAC hash has a new key in each run); the access point; the adapter; the CPU.
4. Own activity as intervals: each heavy action of linkwatch itself with start, end and volume.
5. Typed events where a `Note` text is the only record (the new search for the ISP hop).
6. A baseline that survives retention: a small daily sketch of quantiles for each signal.
7. Labels: the answer of a person to "what was it" for one incident, and a mark "I do X now" before a planned action. The lab truth in the same form.
8. Raw before derived: a limit of the collector must not be the only stored form (`throttled`, `HostAlert`, `overrun`, `state`).
9. The topology with its time: gateway, resolver, ISP hop, VPN route, NAT class.

**F9. My doubts at this point.** (a) One fault at a time is an assumption; two faults at once need a rule. (b) The reach numbers are guesses. (c) T3 can become a second rule system that is as hard to keep as code. (d) The honest engine can say "not known" too often to be useful.
<!-- first-concept:end -->

### 2.2 What stage 2 changed, and why

| # | Change | Reason |
|---|---|---|
| C1 | The columns "accuses, clears, blinds" and "proof, strong, weak" become the four kinds: **act, witness, condition, symptom** | `feature-interaction.md` section 2, accepted 2026-12-22. It has the rule that my columns did not have: a symptom never decides |
| C2 | The evidence table is not a new idea here | `candidates.rs` has it for 10 host suspects: suspect, `explains_s`, strength, `iface_only`. The risk is lower, and the gain is smaller than I thought |
| C3 | The outputs stay two: `Verdict` and `Attribution` | ADR 0002. The judge has one list of faults inside and gives the two values of today, with `Confidence` and `Blind` |
| C4 | Time is intervals and shares, not yes or no | `explains_s`, 80 % (`OBSERVER_RATIO`), 95 % (`GATEWAY_EVIDENCE_SHARE`), 75 % (`LONGEST_OUTAGE_COVER_SHARE`), "the longest counts, never the sum" |
| C5 | New column **family** | X2 and X8: four signs of one adapter fault. Missing only when the whole family is missing. The strongest member speaks |
| C6 | New column **link** from one row to another | 5 pair rules need it: one signal is the result of another (a carrier loss in the tick of "interface gone") |
| C7 | The judge does not use the smallest explanation | Incident 4 of section 5: the smallest explanation names the router without proof |
| C8 | The layer verdict stays code for now | `classify/cross_path.rs` has 230 lines and three ADRs (0010, 0023, 0027). Its hard part is shares of ticks. I am 40 % sure that a table is better |
| C9 | The second layer is not new | ADR 0025 has the usual level for one signal. Task 0637 has "3 days". Task 0774 needs the same for the delay. So: one mechanism for all signals, not a new one |
| C10 | The checks use the fault lab as specified | `fault-lab.md` has the truth file, a scorer that shares no rule, and a naive opponent. I add two checks that need no label (section 6) |
| C11 | Two items leave the preparation list | Checked: counters have `secs`; `rpi_throttled`, `cpu_pct`, `mono_ns` and the probes are stored raw; `SessionMeta.adapters` has driver and kernel |

Not changed: F1, F3 (one mechanism for "not observed"), F4, F6, and most of F8.

### 2.3 The count: do the rules of today fit?

"Fits" means: the correct rule is rows and the judge, with no special code.

**21 rules.** Fit (13): the suspects table; contradiction by scope (`contradicts`); masking M1 and M3; router answer in 95 % of the bad ticks (ADR 0010); `upstream_problem` when the hop is not known (ADR 0009); the DNS cause by server class (`dns_cause`); M18; the busy channel against its usual level (ADR 0025); confidence from the kind of evidence (`network::collect`); a late driver reset is a consequence; power save explains 2 ticks at most; an unsynced clock removes the router log; the hour pattern (second layer).
In part (4): ADR 0027 "the answers must cover the longest outage" (two more numbers and interval cover); ADR 0023 a healthy third path (needs the fact "which line does this path use"); the load incident of a speed test (a special result); a cable without link takes part for 15 s.
Do not fit (4): debounce and merge gap; `dominant_state` with 25 %; the headline vote with `LOCATED_SHARE_MIN`; the Observer Trust score.

**20 closed defects.** Fit (15): 0502, 0350, 0334, 0335, 0622, 0770, 0816, 0819, 0636, 0318, 0316, 0284, 0204, 0388, 0541. In part (1): 0496 (two of its four rules). Do not fit (4): 0371 and 0343 (the live hold), 0154 (headline vote), 0489 (which sessions the pack counts).
The design would have prevented 7 of them: 0318, 0204, 0388 and 0622 (one rule written two times), 0770, 0284 and 0541 (a state used as proof). A wrong number (0502, 0350, 0335) stays possible. A check "each host act has a longest time" would have found 0502.

**16 open analysis tasks.** Fit (12): 0629, 0637, 0656, 0659, 0769, 0771, 0772, 0774, 0775, 0784, 0799, 0857. Do not fit (4): 0773 and 0776 (the cut of time), 0787 (the time base), 0655 with 0658 (headline).

**29 pair rules.** 20 follow from kind, scope, time, family or rank. 5 need a link: weak signal and weak antenna; adapter reset and its own carrier loss; adapter sign and disconnect; damaged frames and watchdog; new public address and network change. 4 stay code: `host_ms` minus router delay; speed test and delay under load; the two rules about findings without an outage.

## 3. The methods

I read only abstracts and search summaries of the papers, on 2026-12-26. I read no paper in full. "Memory" means: I know it only from memory, with no source checked.

| Method | What it needs | Few incidents, no labels | How it explains itself | How it fails | Cost in Rust | Decision |
|---|---|---|---|---|---|---|
| Diagnosis by exclusion (consistency-based; Reiter 1987 [M1]; de Kleer and Williams 1987 [M1]) | a list of parts; for each observation, the parts that it clears or accuses | works with one incident | the list of exclusions is the explanation | a wrong row excludes the true fault; the usual form prefers the smallest explanation, which accuses without proof | small: 30 faults, no search | **Chosen** as the judge, without "the smallest wins" |
| Fault table (D-matrix, fault signature matrix; IEEE 1232 [M2]) | faults against tests in one table | same | a row is readable | faults with equal columns cannot be separated: an "ambiguity group" | a `const` table | **Chosen** as the form. The groups become a check for each platform |
| Codebook correlation (Yemini and others 1996 [M3]) | a table of problems against symptoms; the nearest code wins | works | weak: "nearest" | the nearest code always gives an answer; "not known" has no place | small | Only its idea: choose the signals that separate the faults |
| Boolean network tomography (Duffield 2006 [M4]) | which parts each probe crosses | works with one tick | "all good probes clear their parts" | a path with 10 % loss is not good and not bad; two paths give a very small tree | small | **Chosen** for the table of parts and probes. `verdict_of` has most of it already |
| Parsimonious covering (Peng and Reggia 1990 [M5]) | disorders and their signs | works | the cover | as exclusion with "smallest wins" | small | Not as a rule. It orders the list that a person reads |
| Active probing by information gain (Rish, Brodie and others 2005 [M6]) | the fault table; a probe on request | works | "this probe separates A from B" | more own traffic on a weak host | small | **Chosen** for the advice "what would decide". Not for more probes in the tick |
| Bayesian network, noisy-OR | a probability for each fault and each pair of fault and sign | no data for the numbers | "73 %" explains nothing; a list of likelihood ratios is better | sure and wrong with invented numbers; counts one family many times | small code, large table of numbers | **Rejected** as the judge (design B) |
| Dempster-Shafer, certainty factors (memory) | a mass for each row | no data | weak | strange results when rows conflict | small | Rejected: numbers without a source, no gain over four kinds |
| Decision table with a check for gaps and overlaps (DMN; memory) | the result rule as a table | works | a row | grows when a column is added | a test | **Chosen** for the result rule only |
| Usual level of each signal (median, quantiles; ADR 0025 is one case) | 30 minutes or more of good time for each place | works; needs time, not incidents | "24 % instead of 0.1 %" | a move to another room (X13); a level that is always bad looks usual | small | **Chosen** for the second layer |
| Case-crossover count (Maclure 1991 [M7]) | the time before each outage, and control times of the same home | weak below about 10 outages | "in 6 of 7 outages; in 2 of 70 control times" | a daily trend moves both; so controls come from the same hour | small | **Chosen**, as a count for the person, never as a blame |
| Fingerprints of a crisis (Bodik and others 2010 [M8]) | each signal as low, normal or high against its own history | groups need 3 or more incidents | "these 7 look the same" | with 200 signals some are high by chance in each incident | small | **Chosen** for patterns without a name |
| Change detection (CUSUM, Page 1954; memory) | a series and its usual level | works | a time | many alarms on raw counters | small | Later, for a line that becomes worse in weeks |
| Motif search (matrix profile; memory) | long regular series | works | weak | cost and memory on a weak host; fingerprints of incident windows do the same work | medium | Rejected for now |
| PCA subspace (Lakhina 2004, memory; Ringberg and others 2007 [M9]) | many series | works | none | very sensitive to its two parameters; a large anomaly pollutes "normal" [M9] | medium | Rejected |
| Trained classifier, deep anomaly detection | labelled incidents | no labels exist; lab labels are not homes | none | changes with each training; not repeatable over versions | large | Rejected |
| Causal discovery, Granger tests, root cause tools of large services | many incidents, steady systems | no | a graph | one study found that simple rules equal the best tools on easy fault sets ([S3] of `fault-lab.md`; I did not read it) | large | Rejected |
| Tests without labels: leave one out (metamorphic testing; memory) | sessions, no truth | works | a counted contradiction | finds only contradictions, not all errors | a test | **Chosen** for section 6 |

**Research on home networks.** WTF [M10] finds "access link or home Wi-Fi" with packet arrival patterns and the local delay, on the home router. WiSlow and a study of user-level probing [M11] find Wi-Fi causes with probes of a client. Each tool uses a small number of chosen signals and simple detectors. I found no tool that puts 200 signals into one general learner. Several of them need the router as the measuring place, which linkwatch does not have. This supports the present rule: an answer of the router is the best witness.

## 4. The design

### 4.1 Data flow

1. **Collectors** store facts. Each fact has a time on the monotonic clock and a scope: socket, path, adapter, host, router.
2. **Coverage** answers for each signal, path and time: observed, or not observed with the reason. It reads the signal set (ADR 0024), `reader_state`, the gaps, `not_seen`, and the hold time of a level.
3. **The cut of time** stays as today: states, episodes, incidents.
4. **Rows** turn the facts of one incident into evidence items. An item has a fault, a kind and an interval inside the incident.
5. **The judge** gives the candidates, the group, the open faults and the trace.
6. **The result rule** turns them into `Attribution`, `Confidence`, `Blind` and the evidence lines of today. The group gets the `Verdict` name.
7. **Advice** lists the rows that were not observed and that would separate the group.
8. **Second layer**, beside 4 to 7: usual levels, fingerprints, repeats, counts. It writes findings and proposes rows. It changes no result.

### 4.2 The tables

All tables are `const` arrays in Rust in `lw-core`. They are not files, and there is no parser. A condition of a row is a small pure function with a name.

| Table | One row is | Columns |
|---|---|---|
| **T1 catalogue** | one stored value | record and field; kind (counter, level, event, probe); unit; base; scope; period; hold time of a level; form of "not read"; reader name; platforms; meaning id (0652); privacy class; first row that reads it, or "collected only" |
| **T2 parts and probes** | one probe or one witness | the parts that it crosses, in order. `gw` on a Wi-Fi path: host, adapter, air, access point, router. `isp`: the same, then router WAN side, line, hop. `net`: the same, then internet, target |
| **T3 evidence** | one signal that judges | id; fact and condition with named limits; **kind**; fault; scope; time (before, after, longest time, "must come first", window backwards); **family** and rank; precondition (clock synced); own activity that removes it; **link** to a row that it explains; message code |
| **T4 faults** | one part with one way to fail | party (host, home network, provider); longest time; family that can show it; `Verdict`, `NetworkCause` or `Suspect` name; text |

Example rows of T3, with the names of today:

| Row | Fact | Kind | Fault | Time | Family |
|---|---|---|---|---|---|
| `router_answered` | `gw.ok` or `isp.ok` in a bad tick | witness | clears adapter, air, access point, router LAN side | the tick | – |
| `other_path_ok` | another path with a read link is `ok` | witness | clears router, line, internet and each fault of the whole host | the tick | – |
| `driver_gone` | `HostAlert{driver_reset, cause: gone}` | act, host | adapter stopped | at most 1.5 ticks after the start; explains 60 s | adapter |
| `tx_watchdog` | `TxWatchdog.grew` | act, host | adapter stopped | window backwards (0659) | adapter |
| `speed_test` | `Sample.speedtest_active` | condition, host | own load | its ticks and 5 s; 30 s at most | own load |
| `late_ticks` | `Sample.overrun` and the gap of `mono_ns` | condition, host | late host | the wall time of the late ticks | late host |
| `power_save_on` | `Wifi.power_save` | condition, host | power save | 2 ticks at most | – |
| `ap_ended` | `WifiDisconnect{by_ap}` that is no timeout | act, network | access point | near the start | – |
| `assoc_timeout` | `WifiDisconnect{timed_out}` | symptom | none: one line | – | – |
| `air_raised` | `ChannelLoad` against its usual level | condition | air; blinds router and line | the busy time | air |
| `router_wan_event` | `RouterFacts`, WAN uptime back | act, network | router WAN side or line | 30 to 120 s, the windows of today | – |

### 4.3 The judge

For one incident window W of a path:

1. Take as candidates each fault whose part is on the way of a failed probe (T2). Add the fault "unknown".
2. Make an interval inside W for each row that has a fact. Mark a row as "not observed" when coverage says so.
3. A **witness** removes a candidate for the ticks that it covers. A candidate is out when it is removed in 95 % of the bad ticks. The share is the constant of today.
4. An **act** supports its fault for its longest time at most. In a family the strongest member counts one time.
5. A **condition** supports its fault weakly. It also blinds the parts behind it, when no witness saw past it.
6. A **symptom** supports nothing. It gives one line.
7. A row with a link removes the support of the row that it explains.
8. A host fault whose family was observed and silent is out "by silence". This is never a reason for high confidence.
9. A candidate with no support whose whole family was not observed is **open**, for its longest time at most (M18).
10. Each step writes the row id. This list is the evidence list.

The judge has no number of its own. Each limit belongs to a row or to the result rule.

### 4.4 The result rule (a rule of a person)

It is the order of `feature-interaction.md` section 5, as one decision table over what the judge found:

| The judge found | Result |
|---|---|
| W was not measured (gap, unread link) | not known |
| An act of the network | network; high; host share by the ratios of today |
| A host act or a strong host condition covers W, and nothing contradicts it | `observer_confirmed` |
| A weak host condition covers W, and nothing contradicts it | `observer_likely`, low |
| A blind with no witness, or an open fault that can cover W | `inconclusive`, low, with the list of what is open |
| Each host fault is out or too short, and none is open | network; medium with a witness of another path, else low |

The group gets its name from a table of part sets: {adapter, air, access point} is `wifi_problem`; {line, internet} is `upstream_problem`; {router, line, internet} is `router_or_beyond`; one path with no router answer is `single_path`. Four of the 12 `Verdict` values are names of such groups. Each came from one ADR after a defect (0009, 0010, 0023, 0027). A group with no name gets a sentence made from the names of its parts.

### 4.5 A new signal from start to end

**Signal 1: packets that the own probe sockets lost (V17, task 0844).** A good fit.

1. The collector stores the count in the run counters, with `secs` and a reader name.
2. T1: one row. Scope: socket. Base: the probes of the same interval.
3. T3: one row. Kind: act of the host. Fault: "this host threw the answer away". Time: the read interval.
4. T4: one new fault with one text in two languages, because a person must read a new reason.
5. Tests: one row in the scenario table of task 0657; one row in the fault lab (a full socket buffer); the property tests run on it with no change.
6. No change of the judge, of `IncidentFacts`, of `contradicts`, of the M18 table. On a Mac the row is "not observed", and the fault is open with no new line of code.

**Signal 2: count of Bluetooth connections (V40, task 0847).** The meaning is not known: decision D3 of the inventory asks if it moves with Wi-Fi faults.

1. T1: one row. No T3 row. So it can change no result.
2. The second layer uses it at once: it is in each fingerprint, and the count "in N of M outages" exists.
3. Only when the count is clear in the lab or in two homes, a person writes one T3 row: condition, weak, on the air of a 2.4 GHz path, one line, no blind.

**Signal 3, the awkward one: counters of the driver with their own names (V45, task 0686).** The names come from the driver. One name can have two meanings in two drivers.

1. T1: one row for the whole set, kind "named counters".
2. No T3 row is possible without a list of names for each driver. A person writes that list, driver by driver. The table does not make this cheap.
3. The second layer can use each name as a separate signal: "counter X of this driver rose in 6 of 7 outages".
4. The same limit holds for retries, noise and rate on two platforms (task 0652): T1 needs the meaning id, and a row names one meaning.

### 4.6 The three complete designs

| | **A** table and judge | **B** probability model | **C** the rules of today, cleaned |
|---|---|---|---|
| Core | sections 4.1 to 4.5 | a node for each fault and each sign; noisy-OR; exact inference; a blame above a limit, with unequal prices of the errors | `IncidentFacts` and the branches stay; the kinds become an enum on each evidence line; the property tests; coverage; the second layer |
| Needs | rows of a person | about 200 signs times some numbers each, and a prior for each fault | each new signal in about 6 places |
| A missing signal | one mechanism (step 9) | natural: the sum over the unknown value | one check for each suspect (task 0629 has size `l` for this) |
| Explanation | the trace | a number; ratios for experts | the lines of today |
| Typical failure | too many "not known"; a table that grows special columns | a sure false blame from an invented number | a new pair rule for each pair; the list of section 5 of `feature-interaction.md` grows |
| Golden files | stable: a row changes only its own cases | one number can move results far away; a diff is hard to explain | stable |
| Accepted decisions | agrees with ADR 0002 and the four kinds | against INCIDENT-ATTRIBUTION section 8: "the rules stay deterministic and every number is shown" | agrees |
| Cost | medium; the equal result must be proved | small code; the numbers cannot be made | small now, grows with each signal |

**Recommendation: A, reached through C.** The first four steps of section 8 are design C. They are useful alone. The stop point after step S4 decides with a measured count.

### 4.7 Unknown and new faults

1. The fault "unknown" is always a candidate. When no fault has support and none is open, the result is today's "network, low", and the text says "of an unknown kind".
2. The second layer makes a fingerprint of each incident: each catalogue signal as low, normal, high or not observed against its usual level; the length; the hour; the probes that failed.
3. Incidents with near fingerprints make a group. "Not observed" never counts as equal or as different.
4. The person sees a group only from 3 incidents on 3 days (the rule "it repeats" of task 0637). The sentence: "7 outages look the same, and linkwatch cannot name them: Wi-Fi only, 4 to 6 s, counter X high in 6 of 7; in other times in 2 of 70."
5. The person can give the group a name. Later incidents of the group show this name as the person's, not as a verdict.
6. Risk: with 200 signals and 5 incidents, some signals are high by chance. So the text shows 3 signals at most, always with both counts, and it never goes to a provider.

## 5. The worked incidents

All four come from public synthetic fixtures in `testdata/golden/`. I worked them by hand. Nothing was run.

### 5.1 A Wi-Fi fault next to a good cable (`synthetic-dual-path`, 10:01:40 to 10:01:50)

Facts: on `wlo1`, `link.carrier` is true, `gw.ok` is false (`err` timeout) and `net` is 0 of 3, for 10 ticks. On `eth0`, `gw.ok` is true and `net` is 3 of 3. `speedtest_active` is false. `tx_delta` is 500 bytes in a tick. The fixture has no `wifi` records and no events in this time.

1. Failed probes: `gw` and `net` on `wlo1`. Candidates: adapter of `wlo1`, air, access point, router, internet, late host, sleep, own load, unknown.
2. `other_path_ok` covers 10 of 10 ticks. Out: router, internet, late host, sleep. The same host measured `eth0` in time in the same ticks.
3. `speed_test`: observed, no. Own traffic: observed, 500 bytes in a tick, no. Out: own load.
4. Adapter family: a Linux session with no signal set has `driver_reset` as given. Observed and silent: out by silence.
5. `air_raised` and `weak_signal`: not observed, the fixture has no Wi-Fi record. They could blind only the router and the line. The cable cleared both. So nothing is blinded.
6. Group: {adapter, air, access point} = `wifi_problem`. No act, one witness: network, medium. This is the result of `expect.json`.
7. Advice from the table: the rows of the group that were not observed are the signal, the channel load and the disconnect reason. Sentence: "The Wi-Fi readings of this time are missing. With them the report can separate the air from the access point."

Difference to today: only the sentence of step 7.

### 5.2 A fault of the provider with one path (`one-path-wifi`, 10:08:00 to 10:08:30)

Facts: `gw.ok` is true with 3 ms in 30 of 30 bad ticks. `isp.ok` is false. `net` is 0 of 3. The `wifi` records give `signal_dbm` −78 from 10:07:00 to 10:09:35. There is no second path and no router record.

1. Failed probes: `isp` and `net`. Candidates: each part from the host to the internet.
2. `router_answered` covers 30 of 30 ticks, more than 95 %, and more than 3 ticks that are not own activity. Out: adapter, air, access point, router LAN side, and each host fault that stops all probes.
3. `weak_signal` is true (−78 is below −75). It would blind the router and the line. The witness of step 2 saw past the radio, so the blind does not apply. This is ADR 0010 rule 5, from the kinds alone: a witness comes before a condition.
4. The hop was known and is silent. So the fault is at the hop or before it. Out: internet.
5. Left: router WAN side, line. `router_wan_event` would separate them. Its reader (`router_upnp`) wrote nothing here: not observed.
6. Group {router WAN side, line} = `line_problem` with "With one path, the router itself is not excluded." Nothing independent: network, low. This is the result of `expect.json`.
7. Advice from the table: a second path, the WAN state of the router, the router log. Today this is one fixed text (`a_flip_unconfirmed`).

### 5.3 A fault of the measuring host that looks like the network (`synthetic-host-rules`, 10:05:00 to 10:05:02)

Facts: on `wlo1`, `gw.ok` is false, `isp.ok` is false and `net` is 0 of 3, for 2 ticks. `eth0` is `ok`. The `wifi` records, one each 10 s, have `power_save` true from 10:04:10 to 10:06:40. The same drop comes again at 10:08:20 with `power_save` false.

1. Candidates as in 5.1. `other_path_ok` removes router, internet, late host and sleep.
2. `power_save_on`: observed, true, 2 ticks, and 2 is its longest time. It supports the fault "power save", weakly.
3. No other path failed, and the access point did nothing. So nothing contradicts it.
4. Result rule, row 4: `observer_likely`, low. This is the result of `expect.json`.
5. The drop at 10:08:20: `power_save_on` is observed and false. The result is as in 5.1: `wifi_problem`, network, medium. This is the result of `expect.json` too.
6. The same drop on a Mac: the signal `power_save` is missing. The family is not observed, the fault is open, and 2 ticks are inside its longest time. Result: `inconclusive`, low, "this computer does not report Wi-Fi power save". No special rule gave this: it is step 9 of the judge.
7. A hard point: the level is read each 10 s. The judge needs its hold time to say that it was true at 10:05:01. T1 has this column; no record stores it.

A second case in `synthetic-dual-path`, 10:07:35 to 10:07:42: `speedtest_active` is true on both paths, only `wlo1` fails. `speed_test` covers 7 of 7 s: `observer_confirmed`, as in `expect.json`.

### 5.4 The correct answer is "not known" (`one-path-wifi`, 10:04:20 to 10:04:40)

Facts: for 4 ticks, `gw.ok`, `isp.ok` and `net` all fail. Then for 16 ticks `gw.ok` and `isp.ok` are true and `net` is 0 of 3. `signal_dbm` is −55. One path.

1. Candidates: each part from the adapter to the internet.
2. `router_answered` covers 16 of 20 bad ticks: 80 %, below 95 %. So no candidate is out for the whole window.
3. The smallest explanation is one fault of the router: silent for 4 s, then without its WAN side for 16 s. Two faults explain the facts as well: a radio drop of 4 s, and a fault of the internet of 16 s.
4. A judge with the rule "the smallest wins" names the router here. Nothing proves it. The lab would count this as "claimed too much".
5. The judge of this design names a part only when the others are out. Group: {adapter, air, access point, router, line, internet}. Its name is `single_path`.
6. Host faults: observed and silent. So the attribution is network, low, and the layer is not known. This is the result of `expect.json` (`single_path`, origin `unknown`).
7. New: the text can say what is open. "For 4 s the router did not answer. For 16 s it answered and the internet did not. One path cannot say if this was one fault of the router or two faults." Advice: a second path, the router record.

## 6. How to know that it is right

| # | Check | What it measures | Needs |
|---|---|---|---|
| K1 | **Equal results.** The judge runs beside the code of today, in tests only. Each golden snapshot, each private session and each row of the scenario table (0657) must give the same result | steps S4 to S6 change no verdict | no label |
| K2 | **Exhaustive comparison** where the input is small: all combinations of path states and evidence flags of `verdict_of` | the same for the layer verdict | no label |
| K3 | **Difference report** for a step that changes behaviour. Three classes: more careful, less careful, another party. "Another party" stops the step. Each "less careful" line needs a reason | false blame that a change adds | no label |
| K4 | **Leave one path out.** Analyse a session with two paths again with one path hidden. A layer that the one-path result names and the two-path result disproves is one false blame | false blame of the one-path rules, on real sessions | no label |
| K5 | **Leave one signal out.** Hide one signal. The result must not blame the network more, and must not blame another party | the rule of S14: more evidence, never less | no label |
| K6 | **Add a healthy signal.** A new signal that is observed and silent changes no result | a new row cannot hurt | no label |
| K7 | **Fault lab** (0740 to 0745): the row "wrong blame of the network", against the naive opponent. Zero errors in 60 runs mean less than 5 % | truth, for the faults of the lab only | the lab |
| K8 | **Table checks.** Each stored field has a T1 row. Each host act has a longest time. For each platform: the faults that no row can clear | gaps before a session exists | nothing |
| K9 | **Marks of the person** with a kind (preparation P5), and a second device as a witness | truth in a real home, slowly | time |

The number "false blame" has three sources: K7 in the lab, K4 on real sessions, and the "less careful" lines of K3. No one of them is sufficient alone.

## 7. Preparation now, for the collectors

In order. Each item changes what is stored. Data that was not stored cannot come back.

| # | What | Where | Reason | Effort |
|---|---|---|---|---|
| P1 | **Own activity as stored intervals.** Each action of linkwatch that sends traffic or uses the radio writes its kind, path, start and end: sweep, trace, path MTU, hop search, STUN, UPnP poll, DNS tests, speed test, scan, a `calibrate` request | task 0760 gets a stored event beside its lock; `lw-model/src/model.rs` | Own load is the first host suspect. Today only `speedtest_active` and `scan_active` exist, per tick. `LanSample` has no start and no end. Tasks 0672, 0674, 0675 and 0694 add traffic soon | m |
| P2 | **A reason for each missing probe result, and the target.** `Sample.gw` and `Sample.isp` can be absent with no reason. `net` has `ok` and `of` only | task 0669, extended | Without it "not sent" and "no answer" are equal (ANALYSIS-MAP D19). Tasks 0774 and 0775 need it | s |
| P3 | **A reader state for the sources of `HostSample`.** `cpu_pct`, `mem_avail_mb`, `temp_c`, `clock_synced`, `on_battery` are absent with no reason. `throttled` is a `bool` that is not written when false, so "false" and "not read" are the same bytes | `lw-model/src/model/reader_state.rs` (new names), `observer_samples.rs`; with task 0688 or 0686 | Four host suspects read these values. M18 needs "observed and silent" for each | s |
| P4 | **A kind and an end for a mark.** `Mark` has `at` and a free `note`. Add an optional kind from a short list (router restarted, power cut, device moved, heavy use, fault of the provider known, other) and an optional end | `lw-model/src/model/mark.rs`; design `canary-mark-and-stats.md` (not read) | Almost no truth exists. Each month without it is lost. A mark "I restart the router now" is a planned experiment | s |
| P5 | **Typed events for the two `Note` texts that are evidence.** The change of the ISP hop (`lw-run/src/background.rs:220`) and the WAN uptime reset (`lw-run/src/observer.rs:160`). The analyzer finds the first by the start of its text (`analyze/hop.rs`) | task 0669 (the hop); a new small task for the second (0687 is done) | A text is not a contract. A change of the words loses the evidence | s |
| P6 | **A stable key for the router and the access point.** `RtnlEvent.gateway_mac_hash` uses a random key for each run of its listener | task 0761 (the same network), task 0704 (a level for each access point) | "Usual here" belongs to one network and one access point. Without a stable key, a baseline cannot continue after a restart. `PublicAddrEvent.hash` shows the form: a salt of the data folder | s |
| P7 | **The catalogue T1 as a table with a test.** Each new collector adds its row when it lands: scope, unit, base, period, hold time, form of "not read", reader, first row that reads it | task 0755 already asks for "the first reader of each new event"; `docs/design/collection-inventory.md` is the source | The row costs 5 minutes now. Later a person must read each collector again. It stores nothing new, but it stops a ninth form of "not read" | m |
| P8 | **The time of an event against the time of its read.** A row of T1 says which one the record has | P7 | A driver reports a stop 5 s late (X2). The window of a row depends on it | xs |
| P9 | **A daily summary of each level signal** (some quantiles for each day and hour class) | `lw-model/src/daily_summary.rs` | Only when retention is on: it deletes the day files, and `DailyPath` has no level. Retention is off by default, so this can wait | m |

**Open tasks.** Change: 0669 (P2, P5), 0760 (P1), 0688 or 0686 (P3), 0755 (P7), 0761 (P6). Wait for the stop point: 0629 (size `l`; it becomes rows), 0659 (the family), 0754. Go on as planned: 0656 (small, and it corrects a false answer), 0655, 0658, 0769, 0773, 0776, 0787. Become smaller: 0600 (most of its steps are rows), 0857 (its analysis part is step S2).

## 8. The path in steps

Each step is useful alone. Steps S0 to S3 are design C.

| Step | What | Useful alone because | Result of today |
|---|---|---|---|
| S0 | Preparation P1 to P8, inside the collector tasks | the data is complete | no change |
| S1 | The zero line: the first report of the fault lab (planned), and the checks K4 and K5 on the code of today | it gives the number of false blames of today | no change |
| S2 | **Coverage:** one function "observed or not, and why". The rules of today call it | it closes the analysis part of 0857 and is the base of 0629, 0771, 0799 | changes only where a value was not read |
| S3 | The four kinds as a field of each evidence line; the property tests K5 and K6 | task 0656 becomes one line; a new symptom cannot blame | as task 0656 |
| S4 | The 10 host suspects and `contradicts` as rows, with a small judge. Check K1 | one place for the host evidence | no change: equal snapshots |
| | **Stop point.** Go on only if: the rows and the judge are not longer than the 383 lines that they replace (`candidates.rs`, `grade.rs`); 3 special cases or fewer; the reviewer finds a row easier to check than a branch. Else stay with design C | | |
| S5 | M18 (0629) and the adapter family (0659) as rows | a Mac or Windows session gets a correct "cannot judge" | as 0629 and 0659 |
| S6 | Network acts, conditions and blinds as rows (`network.rs`, `blinding.rs`) | `independent` and `contradicts` follow from the kinds | no change, then 0600 as rows |
| S7 | Usual level for each level signal, from the function of ADR 0025 | closes 0774; the base of 0704 | as 0774 |
| S8 | Fingerprints, repeats, names of the person | section 4.7 | new findings only |
| S9 | Parts and probes (T2) for group names and advice. `verdict_of` changes only after check K2 | derived advice | no change |

## 9. The attack

**The strongest reason not to do it.** Most of the 200 values will never judge an incident. `feature-interaction.md` says so: "A part of the list changes no sentence", and its section 8 stops or delays more than 10 items for this reason. The hard defects of the last weeks were not in the part that a table covers. ADR 0027 needed three tasks in two days (0770, 0816, 0819), all about shares of ticks. 0371 and 0343 were in the live hold. 0154 was in the headline vote. If fewer than 15 new signals ever judge, 15 more branches cost less than a judge and the proof of equal results.

**Other weak points.**

1. **A second rule system.** A table that grows columns for each special case is harder to read than a function. Limits against it: Rust `const` tables, conditions as named functions, and the stop point with a count of special cases.
2. **Numbers that look like knowledge.** A table of longest times looks exact. Almost each number is an estimate (INCIDENT-ATTRIBUTION section 6 says so for its own). The table does not make them true. The lab can test a few of them.
3. **Too many "not known".** Each row that is not observed can open a fault. A Mac can then answer "cannot judge" for most outages. This is honest, and the person gets nothing. The lab row "`inconclusive` without need" measures it.
4. **One fault at a time.** The judge handles two faults only as "host and network". Two network faults at one time give a large group. This is correct, but weak.
5. **"Out by silence" is a closed world.** It holds only when the kernel always reports the event. A driver that resets and says nothing is then out, and the network gets the blame. This risk exists today in the same form.
6. **The second layer can mislead.** A count such as "6 of 7" reads as a cause. The text must say "at the same time", and it must never reach a support pack.
7. **I did not prove equal results.** The four incidents of section 5 agree with `expect.json`. That is four cases by hand, not a test.

**The simplest alternative** is design C: steps S1 to S3, the open tasks as planned, and the second layer. It is better when: few new signals judge; one person reviews all analysis changes; the Mac and Windows observers come late or never. It is worse when: 0629 must give each suspect its own check for a missing signal on three platforms; the pair list of `feature-interaction.md` section 5 passes about 40 rows.

**What would prove the design wrong, early and cheaply.**

1. Check K5 on the code of today (some days). If many correct rules of today break "more evidence, never less", the four kinds are too simple.
2. Step S4 on paper: write the 10 suspects as rows. If 3 or more need a column that no other row uses, stop.
3. The next 10 analysis defects after today. If fewer than 5 are in the part that the table covers, stop after S3.
4. Check K4 on the sessions that exist. If it finds no false blame, the rules of today are better than this report assumes, and the gain is only the price of a signal.

## 10. Questions for the owner

| # | Question | Recommended answer |
|---|---|---|
| 1 | May the preparation P1 to P6 enter the open collector tasks now (0669, 0760, 0688 or 0686, 0761), and may P7 enter 0755? | **Yes.** Each is size `s` or `m`, and data that was not stored cannot come back |
| 2 | May a person give a mark a kind, also "I restart the router now" (P4)? | **Yes**, a short fixed list and the free note. It is the only cheap source of truth in a real home |
| 3 | Does the analysis stay without probabilities, also later? | **Yes.** Numbers for a person are counts only ("in 6 of 7 outages"). INCIDENT-ATTRIBUTION section 8 says the same |
| 4 | May the report show a pattern that repeats and has no name? | **Yes**, from 3 outages on 3 days, one sentence, never in a pack for a provider |
| 5 | After the collectors: steps S2 to S4 before task 0629, with the stop point? | **Yes.** 0629 has size `l` because each suspect needs its own check. As rows it is small. The stop point limits the loss to one task of size `m` |

## 11. What I did not read or could not check

- By the brief: nothing in `.git/handover` and `reviews/`, no `.env` file, no `testdata/golden/local-*`. Missing fact: the audit findings behind 0541 and 0770. I used the task texts only.
- Analysis code read in full: `attribution.rs`, `attribution/{candidates,grade,network,blinding,facts}.rs`, `classify/cross_path.rs`, `lw-model/src/signals.rs`. Of `verdict/mod.rs`, `stages/{masking,observer}.rs`, `classify/evidence.rs`, `analyze/witness.rs` and `pack_rules/` I read the function names only. `compare/` and `advisor/`: not read. My statements about them come from ANALYSIS-MAP.md and INCIDENT-ATTRIBUTION.md.
- Not read: `measurer-quality.md`, `canary-mark-and-stats.md`, `ai-export.md`, `lan-and-web-collection.md`, `platform-maximum.md`, `path-trace.md`, `not-measured-time.md`, LIMITS.md, and the ADRs other than 0002, 0009, 0010, 0023, 0024, 0025, 0027.
- Task files: I read the header of 36 open tasks and the section "Why" of 20 closed ones. The fit counts come from these texts and from the documents, not from the diffs.
- Not checked: if the listener of Wi-Fi disconnects has its own reader state (the name `wifi_notices` exists); if a stable router key exists outside `RtnlEvent` (P6); what `calibrate` stores; the fields of the `Wifi` record beyond those in the fixtures.
- The 21 rules and the 29 pair rules are my choice and my classification. Another reader can count 2 or 3 items differently.
- Papers: abstracts and search summaries only. The text of IEEE 1232 was not read. For [M1] the search gave Reiter's paper and only secondary text about de Kleer and Williams.
- Nothing was built or run. No number in this report is a measurement.

## Sources

- [M1] Reiter, "A theory of diagnosis from first principles", Artificial Intelligence, 1987: [copy](https://cse.sc.edu/~mgv/csce580sp17/reiter-diagnosis.pdf). De Kleer and Williams, "Diagnosing multiple faults", 1987: as described in [arXiv 2309.16180](https://arxiv.org/pdf/2309.16180).
- [M2] Sheppard and others on the D-matrix and IEEE Std 1232: [paper](https://www.cs.montana.edu/sheppard/pubs/aero-2011.pdf); NASA report on D-matrix repair: [NTRS](https://ntrs.nasa.gov/api/citations/20140008893/downloads/20140008893.pdf).
- [M3] Yemini, Kliger, Mozes, Yemini, Ohsie, "High speed and robust event correlation", IEEE Communications Magazine 34(5), 1996, DOI 10.1109/35.492975; the method in "A coding approach to event correlation", 1995: [chapter](https://rd.springer.com/chapter/10.1007/978-0-387-34890-2_24).
- [M4] Duffield, "Network tomography of binary network performance characteristics", IEEE Transactions on Information Theory 52(12), 2006: [dblp](https://dblp1.uni-trier.de/rec/journals/tit/Duffield06.html).
- [M5] Peng and Reggia, "Abductive inference models for diagnostic problem-solving", Springer, 1990: [publisher](https://link.springer.com/978-1-4612-6450-7).
- [M6] Rish, Brodie and others, "Adaptive diagnosis in distributed systems", 2005: [IBM report](https://dominoweb.draco.res.ibm.com/reports/rc23698.pdf). The journal name is from memory and not confirmed.
- [M7] Maclure, "The case-crossover design", American Journal of Epidemiology 133(2), 1991: [overview](https://www.publichealth.columbia.edu/research/population-health-methods/case-crossover-design).
- [M8] Bodik, Goldszmidt, Fox, Woodard, Andersen, "Fingerprinting the datacenter", EuroSys 2010: [copy](https://course.ece.cmu.edu/~ece845/docs/fingerprinting.pdf).
- [M9] Ringberg, Soule, Rexford, Diot, "Sensitivity of PCA for traffic anomaly detection", SIGMETRICS 2007: [copy](https://www.cs.princeton.edu/~jrex/papers/pca_tuning.pdf).
- [M10] Sundaresan, Feamster, Teixeira, "Home network or access link? Locating last-mile downstream throughput bottlenecks", PAM 2016: [chapter](https://rd.springer.com/chapter/10.1007/978-3-319-30505-9_9).
- [M11] "Can user-level probing detect and diagnose common home-WLAN pathologies?": [arXiv 1108.2070](https://arxiv.org/pdf/1108.2070v2). WiSlow: named in the search summary only.
