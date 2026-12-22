# 0023. A healthy third path keeps the verdict `mixed`

* Status: accepted (task 0127; decided by the owner, 2026-12-22)
* Date: 2026-12-22

## Context

Two paths fail beyond the router: Wi-Fi is `wan_down` and the cable is `isp_down`. With only these
two paths the verdict is `line_problem`: every path fails, and one saw the ISP hop down. A third
path, for example LTE, is healthy at the same time. Then `classify::compared` gives `mixed`. No ADR
named this case.

## Decision

The verdict stays `mixed`. The behaviour does not change. The rules of `classify::compared`:

1. A layer beyond the router, the router or DNS is named only when every comparable path fails. One
   healthy path (`ok` or `degraded`) stops that.
2. With a healthy path, the roles of the failing paths decide, not their layers. Wi-Fi and a wired
   path fail: `mixed`. Only Wi-Fi fails: `wifi_problem`. Only wired paths fail: `wired_problem`.
   Each path that is not Wi-Fi counts as wired here, LTE too.
3. So two paths of both roles that fail at the same layer beside a healthy path are also `mixed`.
4. A third path that is `unknown`, or wired without link or address, is no witness. The other two
   decide as a pair: `wan_down` with `isp_down` is `line_problem`, `lan_down` with `isp_down` is
   `mixed`.
5. The order of the paths has no effect.

Reason (written by the worker of task 0127; the owner gave the decision): the paths do not agree,
and the monitor does not know whether the third path uses the same line. The owner rule of ADR 0010
is that the network is never blamed falsely, so the verdict names no single layer.

## What the user sees

The headline (`verdict::headline`, code `mixed`): "Paths failed at different points at the same time
— see the incidents for each path." It blames no layer. The incident list shows the state of each
failing path.

## Consequences

* Good: the comparison of paths never blames the line while a compared path works.
* Bad / cost: with LTE as a third path, a real fault of the home line shows as `mixed`. The user
  must read the incidents to find `isp_down`.
* Bad / cost: for rule 3 the words "at different points" are not exact: the two paths fail at the
  same layer.

## Alternatives considered

* `line_problem`, because the two failing paths share the line: the monitor has no proof that the
  healthy path uses another line.
* A new verdict "home line down, other uplink fine": it needs to know the uplink of each path, and
  each surface must read one more value.
