---
id: 0525
title: "Report and pack say when the router never answered; the ISP pack leaves out host notes"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Journey audit J1 (task 0517, gap G9). Run of the 1.0.0 .deb on 2026-12-13 on a path whose gateway
never answered ICMP: `check` said `FAIL iface ... gateway ...: timeout` (code `gateway_silent`),
but `analyze` said "Monitoring a single path cleanly", the finding showed only `router RTT - ms`,
and the ISP pack (`--audience isp --lang uk`) rated the point "Добре" with no line that the
router layer had no data. Some home routers drop ICMP to themselves; then the router layer of
every outage has no proof (`crates/lw-core/src/classify/evidence.rs`: "The gateway never answers
ICMP: no proof"), and the reader is not told. The same ISP pack listed host notes ("peak
temperature 87 °C", "age deletion waits") under the key findings for the provider.
The analyzer is frozen (owner 2026-12-08): this task adds a limit line, no new cause. Start it
only when the owner lifts the freeze or accepts a text-only change. Model: Sonnet.

## Done when

- [ ] When a path had no gateway reply for the whole session (or more than a limit named in
      `limits`), `analyze` Markdown, the support pack and the web report show one limit line in
      EN and natural UK: the router layer of that path is not measured. The headline does not
      say "cleanly".
- [ ] The `isp` and `landlord` packs keep observer notes (temperature, retention) out of the key
      findings; the `admin` pack keeps them.
- [ ] Tests at the lowest layer: a session with no gateway reply fails when the limit line is
      absent; an `isp` pack with a hot host fails when the temperature line is in key findings.
- [ ] Golden diffs, if any, are explained per entry with the `Golden-change` trailer.
      CHANGELOG `Unreleased`.

## How to check

`cargo test` on the CI host and `scripts/verify-changed.sh` with the local fixtures. Remove the
new line from the Markdown: the test fails.
