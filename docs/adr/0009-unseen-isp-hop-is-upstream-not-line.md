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
