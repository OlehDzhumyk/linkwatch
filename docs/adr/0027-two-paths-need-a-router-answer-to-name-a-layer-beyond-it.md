# 0027. Two failing paths name a layer beyond the router only with a router answer

* Status: accepted (task 0770; decisions 1, 3 and 4 changed by task 0816; decisions 1, 2 and 4 by task 0819). Amends [ADR 0010](0010-one-path-names-a-layer-with-gateway-evidence.md).
* Date: 2026-12-23

## Context

With two or more failing paths the verdict took the layer from the states alone. `isp_down` and
`wan_down` also come from a router that never answered in this run. So a router that hangs with its
links up gave "All paths reached the router but failed beyond it", confidence high, when

* the run started, or started again, inside the outage (FAILURE-SCENARIOS A19), or
* the router never answers ping (A20).

No packet reached the router, and a person called the provider for a fault at home. One path alone
has the right rule since ADR 0010.

## Decision

1. **One evidence rule for one path and for more** (`classify::GatewayEvidence`, counted by
   `OutageEvidence` live and offline). When all known paths fail at the ISP hop or beyond, only the
   paths with the proof name the layer. A path has the proof when the router answered in the same tick
   in at least 95 % (`GATEWAY_EVIDENCE_SHARE`) of its counted bad ticks. Ticks of our own speed test or
   scan do not count.
   **In one tick, an answer on one failing path counts for each failing path behind the same router**
   (task 0816, `classify::share_tick`): a router that answers one path does not hang in this tick. It
   counts only when both paths have a counted bad tick at the same time, the path with the answer failed at the
   ISP hop or beyond, and both have the same known gateway address and subnet. This proof of the paths
   together (`proves_router_reached_together`) decides only when no path has the proof alone, and only when
   the path with the longest outage (the most counted bad ticks) has it: a short outage of one path
   says nothing about the rest of a longer outage. Then the ISP hop names the layer by its real answers on these
   paths. One answer: the internet, and in a report the hop must also be known in at least half
   (`ISP_KNOWN_ONE_IN`) of the ticks that name the episode. Only silence: the line. A path on which the hop has
   no result (its probe failed on the host) says nothing; when no path has a result, the line and the internet
   are not separated (`upstream_problem`). One path alone reads only its own answers (ADR 0010).
   **Only a real answer of the hop gives `internet_problem`**, also for a path that has the proof alone, and for one
   path without another (task 0819, `GatewayEvidence::hop_spoke`). A tick without a hop result has the state
   `wan_down` too. So the path must have a hop answer in its bad ticks, and at least as many of them as ticks
   without a hop result: 10 answers and then 190 s without a result do not say that the line works.
2. **Fewer ticks beside another failing path.** One counted tick is enough
   (`MIN_COMPARED_EVIDENCE_TICKS`); one path alone needs three. The second path that fails at the same
   time already shows that the failure is not one lost reply of a radio. This proof gives a
   path a voice; it does not always give its own outage a layer. Live, all failing paths get one result, and when another
   path has a longer outage without proof, decision 4 limits it. A report judges each episode with the paths that failed in at least half
   of it. So it can give two results: when the short outage covers less than half of the long one, the long episode does not
   count the short path (`single_path`, or `wifi_problem` / `wired_problem`), and the short one is `router_or_beyond`.
3. **No path with the proof: `router_or_beyond`**, a new verdict. The router and the connection behind it
   are not separated. The attribution stays `network`. The confidence is medium, because the layer is
   open; a fact of the router itself (a reboot, its log) still gives high. The router can have
   answered in a part of the outage, so no text says that it was silent: "no path proves that the router
   answered through the whole outage". No text blames the provider,
   and the support pack asks the provider for nothing.
4. **A part of the paths with the proof:** that part names the layer, with its usual confidence. The
   sentence then says that not every path proves alone a router answer through the whole outage (`line_part`,
   `internet_part`, `upstream_part`). The proof of the paths together has the same sentence: no text says that a
   path had an answer that only another path had. A report uses this sentence when more than half of the episodes of the layer are
   such episodes. When all paths have the proof, the sentence is the same as before.
   **The answers must cover the longest outage** (task 0819, `classify::cross_path::Beyond`,
   `GatewayEvidence::covers`). When a path with the longest outage (the most counted bad ticks) has the proof alone,
   all paths with the proof name the layer. When none has it, a path with a shorter outage names the layer only
   when its bad ticks with a router answer are at least 75 % (`LONGEST_OUTAGE_COVER_SHARE`) of the counted bad
   ticks of the longest outage. Only the part of its outage that lies inside the longest one counts. If no path
   covers it, the proof of the paths together decides (decision 1), else `router_or_beyond`.
   *Why 75 %:* it is 95 %, the share of the proof, minus 20 % for the time in which a second path notices the same
   fault (5 s of an outage of 25 s). It is also 1 − `NEAR_STATE_SHARE`: a router that is silent in a quarter of an
   outage can be its cause. It is a rule and an estimate, not a measurement: the recorded sessions have one
   pair of outages at the same time, with no difference in the start. It is a share, not a number of seconds: a fixed
   time is too much for a short outage and says nothing about a long one.
5. **An answer of the ISP hop is a router answer** (`classify::router_answered`). The hop is behind the
   router, so the router forwarded the packet. This holds for one path too: a silent router with an
   answering hop was `single_path` and is now `internet_problem`. Discovery never takes the gateway as the
   hop. A hop that the configuration sets to the gateway address is the router, so its answer is a router
   answer too.
6. **A new run keeps no router answer of the run before.** An old answer never proves a new tick: between
   the runs the router can hang, and the computer can move to another network. So a restart inside an
   outage gives `router_or_beyond` live until the new run has the proof.

### Differences between live and offline

The rule is one. Live has the ticks of this run and the debounced state of now; the report has the whole
episode. So these cases differ. In each of them, a result names a layer only with the proof of its own ticks (test
`live_and_offline_differ_only_as_adr_0027_says`, and row H2 of `fs_a19_…`):

| Case | Live | Offline |
|---|---|---|
| A restart inside a router outage: the ticks of the first run prove a dead router | `router_or_beyond` | `router_problem` |
| A restart inside a line outage: the new run never saw the ISP hop | `upstream_problem` | `line_problem` |
| 60 s `wan_down`, then 140 s `isp_down` under our own speed test: our ticks never move the live state, but they change the state of the episode | `internet_problem` | `router_or_beyond` |
| A line outage, then the router hangs in the last 8 % | `router_problem` | `router_or_beyond` |
| Our own speed test runs in the whole outage: our ticks never move the live state, and none of them is evidence | no outage (`all_ok_clean`) | `router_or_beyond` |
| A second path fails only in a part of the outage that is shorter than half of it, and the first path has no proof alone | the layer | `single_path` for the first path (`wifi_problem` or `wired_problem` when the second path worked before, `router_or_beyond` with a third path) |
| The router was silent on one path in 25 % of its bad ticks or more: the nearer failure names that episode | the layer | `mixed`; `router_problem` when each path has this |
| The line fails, then the hop answers and the internet does not (or the reverse) | the layer of now | `line_problem` when `isp_down` has 25 % of the bad ticks or more (`NEAR_STATE_SHARE`: the nearer failure names the episode), else `internet_problem` |
| The ISP hop answers for the first time in the last part of the outage | `internet_problem` or `line_problem` | `upstream_problem` |
| The reverse: at the end of the outage a path loses its link, its address or the router, or its state is not known | `single_path`, `mixed`, `router_problem`, `wifi_problem`, `wired_problem`, `router_or_beyond` or `unknown`, from the state of now | the layer |

The last five rows come from a check of 12,000 generated sequences with two and three paths (task 0816). The
test has one sequence of each.

We do not split the episode at a restart.

Task 0819 adds no other rule for one side. Live compares the outages up to now, so its answer changes with time (tests in
`two_path_cover.rs`):

| Case | Live | Offline |
|---|---|---|
| A line outage, the path with the proof notices it 5 s after the other one | `wifi_problem` (or `wired_problem`) from 2 s after the start, `router_or_beyond` from 7 s, the layer from 19 s | the layer |
| The path with the proof fails at the start of the outage and then loses its link | the layer while both outages have nearly the same length, then as the last row above | no layer beyond the router |

### Stored form

An older linkwatch does not know the new value: it would skip the line or the file that has it, and it would
replace the evidence index with an empty one. So the stored files have `mixed` and one extra field:
`router_unproven` (daily summary, evidence index), `from_router_unproven` and `to_router_unproven`
(`verdict_change`). An older reader shows `mixed`. This one reads `router_or_beyond` back. The field without
`mixed`, or `mixed` without the field, is the plain stored value. The field is absent for each other
verdict. The two directions are in one place, `crates/lw-model/src/model/verdict_stored.rs`. `summary.json` has the
same form for `verdict`; in `verdict_seconds` the seconds are in `mixed`, and `mixed_seconds` has the parts.
The report JSON and the web API have `router_or_beyond` itself. A verdict name that a reader does not know reads as
`unknown`.

## Consequences

* Good: no sentence says that the router answered when it did not, live and in reports.
* Good: an outage with router answers on each failing path keeps its layer, attribution and confidence.
* Bad / cost: an outage with a router answer in all its ticks loses its layer beside a longer silent one that it does
  not cover (task 0819). The Wi-Fi is silent for 300 s, and the cable fails for 150 s of it with router
  answers: the episode of the cable is `router_or_beyond`, medium, too.
* Bad / cost: a router that never answers ping, with a silent ISP hop, never proves a line outage. Two
  paths then say `router_or_beyond`. The advice says how to separate the two.
* Good: two weak paths that lose router replies in different ticks keep the layer (task 0816).
* Bad / cost: when no path has the proof alone, an outage in which the router is silent on all paths in more
  than 5 % of the bad ticks of the longest outage, for example first the router and then its WAN, has no layer
  (as with one path since ADR 0010). Ticks in which only a path with a shorter outage failed do not count.
  A count over the ticks of all paths behind one router needs one more counter, shared by the paths. In 12,000
  generated sequences it changes 6 live results and 12 episodes. The share of answers over all these ticks can
  be much lower than 95 %: a review of task 0816 found 74 % live and 87 % in a report.
* Good: a path that has the proof alone in a short outage does not name the layer of a much longer one (task 0819).
  A start in a router hang of 297 s, and then 3 answered ticks on the other path, gave the provider the fault with
  high confidence. Now it is `router_or_beyond`.
* Bad / cost: a line outage has no layer when only one path has router answers and it notices the fault later than
  in the first quarter of the outage. With 5 s of delay this is each outage shorter than about 20 s, when the first path has no proof. One lost
  router reply is sufficient for that: a line outage of 15 s, the cable 5 s late, and one lost reply on the Wi-Fi before the
  cable fails (14 of 15 ticks are less than 95 %) is `router_or_beyond`; before, it was the line. Two short outages of
  one path in one long outage are not added: each must cover the long one alone.
* Bad / cost: an alert with a small `min_outage_s` can go in the time before the layer is known. It names
  `router_or_beyond`, or only the first path (`wifi_problem` or `wired_problem`) when the second one has not failed
  yet. No second alert goes when the layer appears.
* Bad / cost: the cover rule does not run when a path with the proof has the most counted bad ticks, or an equal
  count. That path then names the layer also for an outage of another path that it covers little or not at all. The
  report can say the line, high, with 0 % to 52 % of the other outage covered: our own speed test removes most
  ticks of that outage from the count, or two outages of equal length overlap only in part. It was so before task 0819.
  Task 0821 is for this.
* Bad / cost: the cover rule compares counts and the start and end of the two outages, not each tick. Ticks that only one path counts (a
  gap, our own speed test) make an error in the share. In 12,000 generated sequences with two and three paths, before and
  after task 0819: ticks in which a layer is named from answers that cover less than 75 % of the longest outage,
  28,179 of 242,246 and 76 of 195,114; `internet_problem` without an answer of the hop, 6,546 ticks and 0. The live
  result changes in 2,629 sequences and the cause or the confidence of 1,786 of 32,036 episodes; 1,522 of
  these lose their layer (`router_or_beyond`). The sequences are made to be hard, so these are not
  rates of a real home. The recorded sessions do not change.
* Bad / cost: a sample has no MAC of the gateway, so "the same router" is the same gateway address and the same
  subnet (`target_network::same_target`, step 3). Two routers of two lines can have the same private address and subnet.
  When both lines fail at the same time, an answer of one router can then hide a silent tick of the other.
* Bad / cost: a session without the tick time in its samples (`Sample::t`) shares no answer: the times of two
  paths differ by some ms.
* Bad / cost: daily summaries and evidence bundles that exist keep their old verdict. A report from samples
  uses the new rule.

## Alternatives considered

* One router answer in the episode proves the whole episode: a router that hangs in the last half would
  blame the line (task 0816).
* `mixed` for this case: its text says that the paths disagree. Here they agree.
* `router_problem`: a line outage behind a router that ignores ping would blame the router.
* Keep the router answer of the run before for some minutes: each time limit is a guess, and the answer
  proves nothing about the ticks after it.
* The new value in the stored files directly, with a format step: an older version could not read the
  session any more.
