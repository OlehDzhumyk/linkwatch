# 0009. An unseen ISP hop gives `upstream_problem`, not `line_problem`

* Status: accepted
* Date: 2026-11-30

## Context

When every path reaches the router and fails beyond it (`wan_down`), only the ISP hop tells the
access line from the internet. On many lines (DOCSIS, a second NAT) the hop never answers, or it
is not found. `classify::verdict` then said `line_problem`: a claim without proof, which a
support pack could send to the ISP.

## Decision

A new layer verdict `UpstreamProblem`: the paths fail upstream of the router; line versus
internet is unknown. `classify::verdict` gives it when every bad path is `wan_down` and the ISP
hop is not known. `line_problem` needs the hop seen down (`isp_down`) on at least one path;
`internet_problem` needs the hop known.

## Consequences

* Good: no surface names the line without evidence. The type says "unknown", not a flag.
* Good: the headline ranks it below a concrete layer and above `mixed` on a tie.
* Bad / cost: one more value on every surface; sessions on lines with a silent hop now show
  `upstream_problem` where they showed `line_problem`.

## Alternatives considered

* `LineProblem` with a "hop unseen" qualifier: every surface would need to read the flag, and
  one that forgets it repeats the false claim.
* `Mixed`: it means "different layers at the same time", which is not this case.

## Addendum (2026-11-30): the headline of a session with a located fault

An `upstream_problem` episode comes from a time when the ISP hop was not known in that run. A
later episode of the same session can see the hop: down (`line_problem`) or up while the
internet fails (`internet_problem`). The headline counts episodes, so three early
`upstream_problem` episodes outvoted one `line_problem` episode, and the headline said "the ISP
hop was not seen" for a session that saw it down.

Rule: `verdict::dominant_cause` picks the winner with every counted episode, `upstream_problem`
included, so it votes against layers inside the router (`router_problem`, `wifi_problem`) as
before. Only when the winner is `upstream_problem` and the located episodes (`line_problem` and
`internet_problem`) are at least `LOCATED_SHARE_MIN` (1/3, `verdict::limits`) of all episodes
beyond the router (located plus `upstream_problem`), the headline names the located layer with
the most votes. Every episode keeps its own cause in the incident list, the Markdown and the
support pack.

Reason: an `upstream_problem` episode has no evidence about the layer beyond the router, but it
is evidence that the fault is beyond the router. So it keeps its vote against the router and
Wi-Fi layers. A located episode tells the layer only for its own time: when the session saw the
hop in a fair share of its beyond-router episodes, the headline names that layer and does not
say "not seen" about a hop that the session saw. One short located episode does not speak for
many unlocated ones: 20 `upstream_problem` episodes and 1 `internet_problem` episode stay
`upstream_problem`. The episodes are not moved to the line: no surface names the line for an
episode without the hop seen down.

The first form of this addendum (task 0150) dropped the `upstream_problem` votes when any
episode was located. That also changed the vote against the router (3 upstream + 1 internet +
2 router gave `router_problem`) and let one short episode set the headline (task 0154).
