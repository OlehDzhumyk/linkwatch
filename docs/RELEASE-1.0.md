# linkwatch 1.0: definition and checklist

**Historical: 1.0.0, 1.1.0 and 1.1.1 are released. Do not read the states below as open work; the open work is in [tasks/](../tasks/README.md).**

Status: 2026-12-06, after one independent Opus review of the draft; states updated after the
merges at 1704908 (CI green on the device CI host). Kept by the 1.0 coordinator.

1.0 means: a person with one Wi-Fi path (or Wi-Fi and a cable) records days of data, and the
report names where the connection fails, or says what linkwatch cannot see. It never blames the
network for a fault of the measuring host, and never blames the provider without evidence. After
1.0 the stored session format, the config keys, the CLI flags and the JSON API change only by
adding, and a test fails when one is removed or renamed.

"1.0 ready" = every CODE criterion is closed and verified, and every OWNER and DEVICE/DATA
criterion is in `HANDOFF.md` "Needs owner" with options and a default. The release (version
1.0.0, tag, publish, deploy) is the owner's step (O6).

Focus after 0224 and 0414 (owner 2026-12-08): evidence collection and the canary journey, [design/EVIDENCE-AND-CANARY.md](design/EVIDENCE-AND-CANARY.md) (tasks 0418-0435; owner 2026-12-08: 0421-0425 are in 1.0, which replaces O1 a).

Classes: **CODE** = agents can close it. **OWNER** = needs an owner decision. **DEVICE/DATA** =
needs a device, a real recorded night (private, local only), labels, or a Raspberry Pi.

## 0. Quality baseline (no number may be worse at the end)

Taken at `f1636d6` (master, 2026-12-06), from the repository root.

| Number | Command | Baseline | At 1.0 |
|---|---|---|---|
| GitHub CI on master | `gh run list -L 1 --branch master` | green, run 47662011098 | |
| Test functions | `grep -rE '^\s*#\[(tokio::)?test' --include='*.rs' crates src tests \| wc -l` | 670 | |
| Ignored tests | `grep -rE '#\[ignore' --include='*.rs' crates src tests \| wc -l` | 12 (perf only) | |
| `#[allow(` in Rust | `ak ratchet check` (rule `allow`) | 0 | |
| `#[expect(` in Rust | `grep -rE '#!?\[expect\(' --include='*.rs' crates src \| wc -l` | 8 | |
| Ratchet `test-sleep` | `ratchet-baseline.toml` | 9 in 6 files | |
| Ratchet `test-wall-clock` | `ratchet-baseline.toml` | 35 in 6 files | |
| Ratchet result | `ak ratchet check` | 0 failures, 0 exceptions | |
| Size baseline: long functions | `tools/size-baseline.json` `functions` | 13 | |
| Size baseline: long files | `ratchet-baseline.toml` rules `file-lines`, `test-file-lines` (was `files` of `tools/size-baseline.json`) | 16 | |
| `ak status` | `ak status` | 0 problems, 0 CONFIRMED must, 0 review pending | |
| `cargo deny` ignores | `deny.toml` | 2 (chrono, paste: unmaintained, no known hole) | |

## 1. Quality gates (CODE)

| Id | Criterion | How to check | State 2026-12-06 | Tasks |
|---|---|---|---|---|
| Q1 | Full CI green on the release commit, local and GitHub | the GitHub CI run id of that commit; `packaging/publish-release.sh` refuses a commit without one | green on master | each merge |
| Q2 | Every number of section 0 is equal or better | section 0 commands | baseline taken | end of the run |
| Q3 | `architecture-reviewer` and `quality-reviewer` on `v0.13.0..HEAD`; a second-family pass on verdict and web paths; no open CONFIRMED must | review files; `ak status` | not run for this range | end of the run |
| Q4 | Security review of web input, the token, redaction and the support pack | `/security-review` report; each finding closed or in a task | not run for this range | end of the run |

## 2. Collector (priority 1)

| Id | Criterion | How to check | State 2026-12-06 | Tasks | Class |
|---|---|---|---|---|---|
| C1 | Audit 2026-12 findings closed | each finding has a test that fails on the old code | done: F1-F4, F6-F8 (0300 merged at 1704908; 0285, 0301, 0286, 0288); 0300 round-2 should done (0316, with 0318: one outage-evidence counter live and offline; a layer needs max(debounce, 3) ticks that are not our own; second-family review 2 rounds); F5 (0287: a line keeps the time of its send, not of a late write) | 0287 | CODE |
| C2 | Review follow-ups of the collector fixes closed | tests named in the tasks | open | 0304, 0305 | CODE |
| C3 | The session format has a version and one written rule; a frozen v0.13.0 session and a session resumed across an upgrade (lines of both versions) load with a pinned `expect.json` | golden tests | done: version `v` and the rule in CONTRACTS.md "Session format" (0237); one reader rule for every reader (0328); frozen fixtures `frozen-v0.13.0` (the v0.13.0 writer) and `upgrade-v0.13.0` (v0.13.0 run, then a master run, gap inside an outage) with pinned expectations; a renamed `gw`, `speedtest_active` or `t` fails both (0308). Not covered: Wi-Fi and host lines (follow-up with 0309) | 0308; 0331, 0332 | CODE |
| C4 | "Change only by adding" is enforced: committed snapshots of the config keys, the `--help` tree, the API bindings and the session field list; a test fails on a removed or renamed entry | the test, run with one key renamed (fails) | part 1 done: config keys and enum values (read from the reader's own errors, so an unset `Option` key counts) and the CLI (flags, values, defaults, argument counts, global, env, required) in `testdata/compat/`; 13 mutants checked in Docker. Not covered: the types and units of config values. Part 2 open (API bindings, session fields) | 0309 | CODE |

## 3. Analyzer (priority 2)

| Id | Criterion | How to check | State 2026-12-06 | Tasks | Class |
|---|---|---|---|---|---|
| A1 | One Wi-Fi path names the failed layer when the gateway proves the radio carried traffic; weak or busy Wi-Fi does not blind it; a committed one-path golden fixture shows it | the fixture's `expect.json`; tests of 0300 | layer verdict done (0300, second-family review: safe, confidence high); one live one-path fact for every surface (0317); evidence rules one counter live and offline (0316, 0318); no committed one-path fixture | 0310, 0299, 0298, 0294 | CODE |
| A2 | One threshold in one place: weak signal, retry share | `grep -rn --include='*.rs' -- -75 crates` hits one constant (plus tests); a test at -75 dBm and at retry 60 | 4 copies: two `limits.rs`, `lw-support-report/src/points.rs:37`, `lw-router/src/advice.rs:83`; `<=` against `<`; retry `>=60` against `>60` | 0293, 0131 | CODE |
| A3 | A live outage keeps its layer headline (an old DHCP change does not replace it) | test of 0291 | open | 0291 | CODE |
| A4 | Live loop, full load and `--reclassify` give the same report | agreement test of 0236 | done (0236); 0172 duplicates it | close 0172 | CODE |
| A5 | Session list, report, compare and support pack agree for one session | tests of 0261 | open | 0261 | CODE |
| A6 | Each handled row of `docs/FAILURE-SCENARIOS.md` has a test that fails when the verdict is wrong | `tools/check-scenarios.py`; tests of 0152 | rows checked for presence only | 0152 | CODE |
| A7 | Compare and advice do not rank a room worse because of a polluted observer | test of 0222 | open | 0222 | CODE |
| A8 | A channel 6-8 % busy is no anomaly (341 of 396 anomalies of a real night were this) | test of 0198 | open | 0198 | CODE |
| A9 | A support pack ask is built from its evidence list, never from a second count | test of 0176 | the same defect was fixed 5 times, one ask at a time | 0176 | CODE |
| A10 | A dead DNS server among working ones is reported, or listed as unknown (R4) | a test with one of two servers dead | named by `f_dns_server_dead` (0370) | 0311, 0370 | CODE |
| A11 | Perf: 7-day load and 5-min live refresh within 20 % of ROADMAP §9, on the same host type (Docker VM on the Mac) | perf tests | done (0241): A/B against the build before S1, load +10 %, memory -23 %, live refresh equal (ROADMAP §9) | 0241 | CODE |

## 4. Screens and surfaces (priority 3)

| Id | Criterion | How to check | State 2026-12-06 | Tasks | Class |
|---|---|---|---|---|---|
| S1 | Now and Sessions never contradict themselves and never show stale data as live | a `node --test` test of the status function: data older than the limit gives "stale"; the Now headline equals the Sessions row; screenshots with the UI demo script of wave 6 (synthetic data) | open; the UI has type checks only | 0269 | CODE |
| S2 | The support dialog warns first and does not preselect the provider on a Wi-Fi or observer verdict | a `node --test` test of the preselect function for each verdict; screenshots | open | 0279 | CODE |
| S3 | A person without network knowledge sees one problem and the next step | mockup, screenshots, a test that the Now view has one primary sentence | open | 0270 | CODE |
| S4 | Each verdict and attribution reaches the headline, Markdown, support pack, web UI, advisor and alerts, in EN and UK | the daemon on a fake config (0278) fails on a changed headline | no end-to-end check | 0278 | CODE |

## 5. Release preparation

| Id | Criterion | How to check | State 2026-12-06 | Tasks | Class |
|---|---|---|---|---|---|
| R1 | A manual start of `release.yml` publishes nothing; a published release is never replaced; a tag without green CI does not publish | `packaging/publish-release.test.sh` (6 rows; each of 6 mutants fails it); a tag with `-` is a pre-release | done, merged at 12072b2 | 0265 | CODE |
| R2 | The `.deb` matches `docs/INSTALL.md`; an upgrade keeps the config | `packaging/check-deb.sh` in CI; Docker install, upgrade, downgrade, purge | done, merged at 12072b2 (unit `Documentation=` path fixed; `1.0.0-rc.1` packs as `1.0.0~rc.1`, so dpkg orders it before `1.0.0`). The file name keeps the tag form (`-`, no `~`; task 0511), so GitHub keeps the asset name | 0243 | CODE |
| R3 | The documents match the product | a script: each threshold quoted in `docs/INCIDENT-ATTRIBUTION.md` equals its constant; `docs/UI-DESIGN.md` marked built or historical; README and `docs/FEATURES.md` name only existing views, flags and keys | INCIDENT-ATTRIBUTION and UI-DESIGN stale | 0246, 0312 | CODE |
| R4 | One list "what linkwatch cannot see" in `docs/LIMITS.md` (IPv6 not probed yet, radio or router on one path, a DNS server that fails only part of the time, paths on different networks, sessions above about 30 days), linked from `docs/FEATURES.md`; the report shows an item only when the session data proves it applies | the file and its link; a test per report item (one path; a session longer than 30 days, exactly 30 days gives no line) shows the line in the Markdown report and the support pack, EN and UK, and no line when the item does not apply; the IPv6 report line comes with 0228 | done (0313): two report items; IPv6, DNS and different networks are docs only | 0313 | CODE |
| R5 | An ADR fixes the shape of IPv6 data as additive (extra fields in a sample), so 1.0 does not block it | the ADR | not written | 0314 | CODE |
| R6 | The core build does not need the TLS crypto `ring` (ARCHITECTURE §3.5; `rustls-rustcrypto` before task 0495) | `cargo tree --no-default-features --target all -i ring` finds nothing | done: gate in CI and `scripts/ci.sh`, merged at cd2cdc1 | 0315 | CODE |
| R7 | CHANGELOG has a draft 1.0 section; the release PR text is ready | the file | not written | end of the run | CODE |

## 6. Owner decisions (defaults apply when the owner does not answer)

| Id | Question | Options | Default and reason |
|---|---|---|---|
| O1 | New collector signals (0219-0221, 0223-0231) in 1.0? Owner 2026-12-06: **a**. | a) none, the unknowns are named (R4); b) only 0223 (station details: radio or router on one path); c) all of the Night plan list | a: each adds netlink or probe code that no device has checked yet, and ROADMAP freezes new scope until the verdict is validated. 0223 is first after 1.0. |
| O2 | IPv6 probing in 1.0? Owner 2026-12-06: **b** (0228 with 0224, 0226, 0235), confirmed "yes IPv6". | a) not probed, said in the report (R4), shape fixed by an ADR (R5); b) 0228 before 1.0 (size L, needs 0224, 0226, 0235) | a: the ADR keeps the format promise; probing can come in 1.x by adding. |
| O3 | Sessions longer than about 30 days. Owner 2026-12-06: a continuous mode that watches all the time; old data is deleted by age or by a storage budget (task 0326). | a) state the limit (R4) and the report warns; b) bounded aggregates (0238, small result changes) | a: the owner ranked 0238 low. |
| O4 | Cargo features in the release files. Owner 2026-12-06: **a**. | a) all on (0.x rule); b) some off | a: no user loses a function. |
| O5 | Unmaintained crates chrono and paste (no known hole). Owner 2026-12-06: **a**, replace after 1.0. | a) accept for 1.0; b) replace chrono with jiff first (R11) | a: no security fault; R11 after 1.0. |
| O6 | Version 1.0.0, tag, release, deploy; try the GitHub rollback step on the first candidate. Owner 2026-12-06: the lead prepares everything; the owner releases. | owner does it | none: owner only (0133 to retitle). |

## 7. Devices and data

| Id | Criterion | How to check | State |
|---|---|---|---|
| D1 | The release candidate runs one real night (MLME roam and connect, `ifindex` per tick, per-link DNS files): no observer incident caused by linkwatch | live night on a real host | owner decision 2026-12-11: not a gate before the 1.0 tag; the first night of 1.0 on the lab host is D1; a defect goes into 1.0.1 |
| D2 | A 7-day session on a Raspberry Pi stays inside `MemoryMax=256M` | perf test on a Pi | no Pi number |
| D3 | Verdicts on labelled real nights: no network blame on a night labelled observer or Wi-Fi | confusion table test on local sessions | no labels; owner 2026-12-22: no real fixture is made public (0135) |
| D4 | The release candidate on a copied 5-day session (0244) gives the same verdicts as 0.13.0, or each change is explained | replay in Docker on the local copy (private, coordinator) | skipped tonight (owner) |
| D5 | How often masking ends in "inconclusive" for one path (ARCHITECTURE §4.6); if it is the common answer, the report says what to add | count on the local real fixtures (aggregates only) | not counted |

## 8. Not 1.0 (and why)

- **New collector signals and IPv6 probing:** see O1 and O2.
- **0235** (`IpAddr` types): the JSON of an IPv4 address is the same string with either type, and
  the Rust types are no public interface (linkwatch ships a binary, not a library).
- **CVE analyzer** (0282) and **apartment editor** (ROADMAP §1): owner order puts them after
  collector and analyzer quality.
- **Deduplication without a user-visible fault** (0295, 0296), **process and agent tooling**
  (0290, 0292, 0273-0275, 0302, 0109-0112), **cleanups** (0128, 0166, 0184, 0189, 0212, 0216,
  0254, 0255, 0262, 0263, 0297): welcome when a wave touches the files; the size and ratchet
  rules already stop growth.

## 9. Counts

| Class | Criteria |
|---|---|
| CODE | Q1-Q4, C1-C4, A1-A11, S1-S4, R1-R7 (30; R1, R2, R6, A11, C3 done; C1, C4, A1 in part) |
| OWNER | O1-O6 (6) |
| DEVICE/DATA | D1-D5 (5) |
