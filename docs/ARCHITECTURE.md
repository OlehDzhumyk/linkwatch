# linkwatch target architecture

Status: design of 2026-11-28 (after 0.11.1), mostly built; crates of §3.0 done 2026-12-03 (task 0213).
This document describes the structure; §2, §4 and §5 say what is done and what is open. Module rules for each file stay in [CONTRACTS.md](CONTRACTS.md). Product goals
stay in [ROADMAP.md](ROADMAP.md).

## 1. Goal

`linkwatch` has one job: give a correct, explained verdict about where a connection fails.
The architecture must serve three properties, in this order:

1. **Accuracy.** One analysis pipeline. Every user surface (CLI, web, compare, support pack)
   shows the same result for the same session. Every rule can be tested on recorded data.
2. **Clarity.** Pure decision code is separate from IO. A reader can find a rule in one place.
3. **Cost.** The live report on a Raspberry Pi stays inside `MemoryMax=256M` for a 7-day
   session.

Everything that does not serve the verdict is an extension. Extensions must not make the
core harder to change.

## 2. Problems of 0.11.1 and their state

Measured from the code of 0.11.1, not from the docs. The "Where" column names the files of 0.11.1.
All problems are solved except P9.

| # | Problem | Where (0.11.1) | Effect | State |
|---|---|---|---|---|
| P1 | Three session loaders | `main.rs::analyze_cmd`, `compare.rs::SessionView::load_with`, `web/api.rs::analyze_session_raw` | The web report has no `--reclassify` and has a line limit (`MAX_SCAN_LINES`). The same session can give a different result in the web and in the CLI. | Solved, R1: one loader, `lw-session`. The web still has no `reclassify` option; its line limit is `LoadOpts.max_lines`. |
| P2 | Verdict text and headline live in the web layer | `web/api.rs::dominant_cause`, `explain_verdict`, `with_live_verdict` | The Markdown report, the support pack and the web can word the same verdict differently. The rules cannot be tested without HTTP types. | Solved, R2: `verdict::headline`. |
| P3 | `Analyzer::finish()` is about 600 lines | `analyze/engine.rs` | Episodes, cross-path cause, context, router log, incidents, attribution, masking and totals are one function. A change in one stage can break another without a clear test. | Solved, R3: stages. |
| P4 | Two verdict systems without a written relation | `classify::verdict` (layer) and `analyze::attribution` (cause, confidence) | It is not clear which one wins in a headline. `dominant_cause` uses only the first. | Solved, R2: the rule of §3.1. |
| P5 | Golden tests check counts only | `testdata/golden/*/expect.json` | A wrong episode state or cause does not fail a test. Refactoring is not safe yet. | Solved, R0: full snapshots. |
| P6 | Flat top-level modules | 33 modules in `main.rs`; check code in 4 files, router code in 5 files | The core and the extensions look the same. Freezing extensions is hard. | Solved, R5, R6 and task 0213: crates (§3.0). |
| P7 | The live report rebuilds the full session | `web/api.rs::report` | Cost grows with session length. No checkpoint. | Solved, R9: `LiveSession`. |
| P8 | Magic numbers outside named limits | `classify.rs` (half weight, minimum evidence, lost-probe count) | A threshold change has no single place and no reason text. | Solved, R4: `classify::limits`. |
| P9 | IPv4 only, in types | `Ipv4Addr` in `model.rs`, `probe/*` | IPv6 needs changes in many files. | Types solved, task 0235: config targets and the probe API take `IpAddr`, and the IPv4-only probes give `ipv6_unsupported` (the ISP-hop walk gives no hop: `None` and a warning). The recorded `LinkState` fields `ipv4` and `gateway` stay `Ipv4Addr`; IPv6 fields come as new fields (R10, task 0462). |

## 3. Structure

The layers of §3.0, from top to bottom. A crate may use only its own layer and the layers below it.

```
              +----------------------------------------------------------+
  binary      |  linkwatch: main.rs, cli/                                |  arguments, wiring
  surfaces    |  lw-web   lw-support-report                              |  formatting, HTTP, files
  services    |  lw-session   lw-run   lw-check                          |  load, live run, preflight
  extensions  |  lw-router  lw-speed  lw-site  lw-security  lw-notify    |  optional functions
              |  lw-tls                                                  |
  state       |  lw-live                                                 |  live state, minute buckets
  adapters    |  lw-sense (probe, link, wifi, host, lan)   lw-store     |  sockets, netlink, disk
              |  lw-clock                                                |  host clocks
  config      |  lw-config                                               |  config file, validation
  core        |  lw-model   lw-core (classify, analyze, verdict, compare)|  pure: no IO, no clock
              +----------------------------------------------------------+
```

Cargo features: `router-audit` and `cve` (in `lw-router`) and `alerts` (`lw-notify`).
`lw-site`, `lw-security` and `lw-speed` are crates without a feature.

### 3.0 Crates (ADR 0007)

The root `Cargo.toml` is a workspace and the `linkwatch` binary. `default-members` lists every
crate except `lw-tls` (built only with `cve` or `alerts`), so `cargo test`, `clippy` and `build` at
the root cover the workspace. A crate may depend only on crates of its own layer or of a lower one.

What enforces this, and what does not:

- **The compiler:** a crate can import only the crates in the `[dependencies]` of its
  `Cargo.toml`. An import of any other crate does not compile.
- **Clippy in CI:** the banned methods and types of a crate (`clippy.toml`, see below). Clippy
  knows names, not effects: a new way to do the same thing needs a new line.
- **A test** (`tests/layers.rs`, over `cargo metadata --no-deps`): a crate depends on no crate of
  a higher layer, a pure crate (`lw-model`, `lw-core`, `lw-security`) takes no tokio, and every
  crate is in a layer. Normal and dev dependencies both count. The order, lowest first, is written
  in `LAYERS` of the test: model; core; config; adapter; state; extension; service; surface;
  binary. The test is the enforced order; the diagram above and the table below are copies.
- **Review only:** the exact "Depends on" column below, for edges that keep the order (for example
  `lw-config` in `lw-store`), and tokio that comes through a crate from outside the workspace.

| Layer | Crate | Holds | Depends on (linkwatch crates) |
|---|---|---|---|
| core | `lw-model` | shared types (`model`), `Msg`, `freq_to_channel`, `subnet_cidr`, the settings types `Classify` and `Storage` | none |
| core | `lw-core` | `classify`, `analyze`, `verdict`, `compare`, `pack_rules` | model |
| config | `lw-config` | the config file, defaults, validation, `HttpUrl`, readiness risk codes | model |
| adapter | `lw-clock` | the monotonic clock, the boot clock and the boot id | none |
| adapter | `lw-sense` | `probe`, `link`, `wifi`, `host`, `lan`, `clock` (`lw-clock` again) | model, clock |
| adapter | `lw-store` | the session files: writer, reader, recovery | model, clock |
| state | `lw-live` | the live state (`Live`), minute buckets (`agg`) | model, config, store (its `Sink`) |
| extension | `lw-tls` | the TLS client of `cve` and `alerts` | none |
| extension | `lw-notify` | alerts (feature `alerts`; without it the same API drops them) | model, config, tls |
| extension | `lw-security` | passive security detectors | model |
| extension | `lw-site` | the site model | core (compare types), config (the error rule `toml_text`) |
| extension | `lw-speed` | the speed test | model, sense |
| extension | `lw-router` | UPnP telemetry, the advisor; features `router-audit`, `cve` | model, clock, config, live, tls (not core: `clippy.toml`) |
| service | `lw-session` | `session::load`, `LiveSession` | model, core, store |
| service | `lw-run` | live measurement, `control`, the `Frontend` seam | model, config, core, sense, store, live, notify, security, site, speed, router |
| service | `lw-check` | preflight | model, config, sense, store, router, run |
| surface | `lw-support-report` | the support pack | model, core, session, router, site |
| surface | `lw-web` | the JSON API and the UI | model, core, live, store, session, run, router, site, support-report |
| binary | `linkwatch` | arguments (`main.rs`), commands and wiring (`src/cli/`) | check, config, core, model, run, session, site, store, support-report, web |

What the dependency lists of today give (by the compiler, while a list stays as it is):

- The store does not depend on `lw-sense` (task 0583), so it has no netlink. The caller of
  `store::open` gives the check "is the clock in sync" (`SyncCheck`); each retention pass calls it.
- The store depends on no configuration crate and no live state, so it cannot import them: its
  settings type `Storage` is in lw-model (as `Classify`), and it tells a `Sink` what it wrote;
  `Live` implements the `Sink`.
- `run` depends on no surface. The binary gives `run::run` a `StartFrontend` (`src/cli/wire.rs`
  starts the web server) and `run` hands it a `Frontend`: live state, data folder, site,
  control handle and a stop signal.
- The features of the binary (`router-audit`, `cve`, `alerts`) turn on the features of `lw-web`,
  `lw-check` and `lw-run`, which turn on those of `lw-router` and `lw-notify`.
- ts-rs derives are behind a feature `ts` of each crate that has API types. The binary's
  dev-dependency `lw-web` with `ts` turns them on for `cargo test` of the workspace.
- Banned methods and types are in the `clippy.toml` of a crate (W11): the pure crates
  (`lw-model`, `lw-core`, `lw-security`) ban the clock, files, the environment, threads, sockets
  and subprocesses; `lw-live` and `lw-support-report` ban all of these except the clock, and
  `lw-live` also bans tokio tasks, timers, files and sockets by name (it takes only the tokio
  feature `sync`, but a workspace build gives every crate all tokio features); `lw-router` bans
  entry points of `lw-core` (task 0346); every other crate takes the root file (no subprocess).

**Where the files are.** Every library crate is `crates/<name>/` with its sources in `src/`.
The root `src/` holds the binary (`main.rs`, `cli/`) and the UI project `src/web/ui/` (TypeScript,
its compiled files and the API bindings): `lw-web` embeds it with `include_str!`, and the UI
tools (`package.json`, `scripts/check-ui.mjs`, the size ratchet) read it at that path.

A crate root keeps the old module paths with aliases, for example `use lw_model as model` and
`use lw_core::{analyze, classify}`, so `crate::model::..` reads as before (as W1 to W4 did).
`lw-router`, `lw-speed` and `lw-check` use the crate names directly (`lw_model::..`).

### 3.1 Core (pure)

Rules: no sockets, no files, no `Utc::now()`. Time comes in the data. Every threshold is a
named constant with a reason, in one `limits` module per area, or a `config` field.

- `model`: shared types. Config targets are `IpAddr` (task 0235); the recorded `LinkState` addresses
  stay `Ipv4Addr`, and IPv6 data comes as new fields (R10, task 0462). The event kinds are in
  `model/event_kind.rs`. A new kind also needs a decision in the bundle rules (§3.4) and the guest
  rules (§3.3).
- `classify`: per-tick path state (`instant_state`, `PathClassifier`) and the instant layer
  verdict (`verdict`). Magic numbers move to `classify::limits` (P8). One path names a layer
  only with the gateway evidence of its episode (`one_path_verdict`, ADR 0010).
- `analyze/`: the session pipeline, as explicit stages (P3):

  | Stage | Input | Output | File (`analyze/`) |
  |---|---|---|---|
  | `ingest` | envelopes | `Ingested`: typed per-path parts (`accs.rs`), closed episodes, event index | `ingest.rs` |
  | `episodes` | bad ticks of a path | `ClosedEp`: when, where, state, onset, `OwnTicks`; no cause yet | `stages/episodes.rs` |
  | `cross_path` | closed episodes, the link part of every path | `PathContext`: layer verdict, other failing paths | `stages/cross_path.rs` |
  | `attribute` | closed episodes, cross-path results, events, host, the radio part | `Episode` with cause, `Finding` and origin | `stages/facts.rs`, `attribution/` |
  | `context` | episodes, events | notes, router log matches | `stages/context.rs` |
  | `iface_report` | paths, episodes | totals per interface, band and hour | `stages/iface_report.rs` |
  | `incidents` | episodes | merged incidents and their counts | `stages/incidents.rs` |
  | `masking` | findings, session data | session blinds, the confidence cap | `stages/masking.rs` |
  | `summary` | all above | `Report` | `stages/summary.rs` |

  Each stage is a function with a typed input and output. `Analyzer::report` only calls the
  stages in order. Each stage has its own unit tests. An `Episode` always has a cause and a real
  finding: stage `attribute` makes it from a `ClosedEp`. A stage takes only the parts of the path
  state that it reads (`accs::Parts`): `cross_path` and `observer` the link part (`observer` also
  the own load), `attribute` the radio part, `context` the link and radio parts, `masking` the
  hour and own-load parts. Only `iface_report` takes the whole path state: it reads every part.

- `verdict/`: the one place that turns a `Report` (plus an optional live layer verdict)
  into what a person reads (P2, P4):
  - `headline(report, live) -> Headline` (code, args, severity). It replaces
    `dominant_cause`, `explain_verdict` and `with_live_verdict`.
  - The rule between the two systems is written here: the **layer verdict** says *where* the
    path broke; the **attribution** says *whether the network is to blame* and *how sure we
    are*. The headline uses the layer verdict of the incidents that the attribution keeps as
    network incidents. An observer or inconclusive incident never sets the headline layer.
  - **One rule "counts as network-caused"** (`Episode::is_network_caused`): the attribution is
    `Network`, `NetworkDespiteHost` or host plus network, the origin is not `Observer`, and the
    episode is not load-provoked. The headline layer, `Report.network_incidents` and
    `Report.incidents`, the `f_incidents` finding, the cross-session clusters and the support
    pack all use this one function. An incident whose episodes are all inconclusive has its own
    count, `Report.inconclusive_incidents`. It is shown as "could not be attributed" and is never
    sent to an ISP as a fault. The cause of an incident comes from its longest network-caused
    episode only.
  - Text comes from message codes (`Msg`), so the CLI, Markdown, web and support pack use the
    same words in every language.

- `compare`: multi-session logic on `SessionResult` values only (identity, fingerprint, clock
  facts, `Report`). It loads nothing; `session::load` does (P1, W3).

### 3.2 Services

- `lw-session` (`crates/lw-session/src/`, P1, P7): the only code that turns a session folder into
  results.
  ```rust
  pub struct LoadOpts {
      pub reclassify: bool,
      pub router_log: Vec<RouterLine>,
      pub max_lines: Option<usize>, // most lines per stream; None: all (CLI). The web sets a limit.
  }
  pub fn load(dir: &Path, opts: &LoadOpts) -> Result<SessionResult>;  // meta, report, gaps, fingerprint
  ```
  The CLI, `compare`, the web and the support pack call it. `load` merges samples and events in
  time order (`by_time.rs`, rule `analyze::hop::event_first`) and reads the other streams as sets.
  A stream longer than `max_lines` keeps its newest lines (`cap.rs`), and the report says so.
  `LiveSession` (R9, `live.rs`) keeps the analyzer and one read position per stream, so a live
  report reads only new lines (ROADMAP §9) and has no line limit. The web cache (`REPORT_FRESH`)
  is in `crates/lw-web/src/api/report_cache.rs`.
- `lw-run` (`crates/lw-run/src/`): live measurement. Tick logic (`tick.rs`, `tick/`) is apart from
  the tasks. It uses `classify` and writes through `lw-store`. `lib.rs` has the shared context
  (`Ctx`) and the run; `supervisor.rs` restarts and stops the tasks.
  `availability_pct` of `summary.json` follows the report's rule from its one place
  (`lw_core::analyze::availability`): a path counts from its first tick with link, every bad tick
  counts, and the session number is the lowest measured path (null without one). It covers the last
  run only and cannot leave out observer episodes, so the session list gives the report's number
  when the web has built the report and the stream files are unchanged since (`lw-web` `index.rs`),
  else `summary.json` (owner rule 2026-12-08, task 0261).
- `lw-check` (`crates/lw-check/src/`, R5): preflight. `lib.rs` (items and output), `host.rs`,
  `deep.rs`, `calibrate.rs`, `readiness.rs`.

### 3.3 Surfaces

Surfaces format and transport. They hold no rules.

- `src/main.rs`: argument parsing and one call per command. The commands that load sessions, the
  calibration and the wiring of `run` to the web are in `src/cli/` (`reports.rs`, `calibrate.rs`,
  `wire.rs`).
- `lw-web` (`crates/lw-web/src/`): `api/mod.rs` has the route table, errors and shared helpers. One
  file per area: `live.rs`, `report.rs`, `sessions.rs`, `site.rs`, `router.rs`, `control.rs`; also
  `auth.rs` (token, same-origin, JSON and rate-limit checks), `index.rs` (the session index that
  sessions, plan and control share), `report_cache.rs` and `report_types.rs`. What a guest sees:
  `guest_view.rs`, with the rules of the records in `guest_view/records.rs` and of the events in
  `guest_view/events.rs`. Handlers call
  `lw-session` and `verdict::headline` (R7). Beside `api/`: `access.rs` (the guard of every
  request: token, cookie, Host check, security headers) and `signin.rs` (the sign-in page).
- `lw-support-report` (`crates/lw-support-report/src/`): consumes `SessionResult` and `Headline`.
  Keeps redaction and rendering. Its rules are in `crates/lw-core/src/pack_rules.rs` and
  `crates/lw-core/src/pack_rules/`: the faults, the asks, the evening surge, the point status, the
  readiness and the ruled-out facts, with their thresholds in `pack_rules/limits.rs`.

### 3.4 Adapters

`lw-sense` (`probe/`, `link.rs`, `wifi/`, `host.rs`, `lan.rs`), `lw-store` and `lw-clock` (`mono_ns`, `boot_ns`,
`boot_id`; `lw_sense::clock` re-exports it).
The copy rule of an evidence bundle is `lw-store/src/evidence/redact.rs`, with the rules of the records
in `redact/records.rs` and of the events in `redact/events.rs`.
`lw_store::read::iter` gives one iterator per stream. The time merge of samples and events is not
in the store: it lives in `crates/lw-session/src/by_time.rs`. The probe API takes `IpAddr` (task
0235): `ping` and `query_with_answers` give `ipv6_unsupported` for an IPv6 address, and
`discover_isp_hop` gives no hop. IPv6 probes are in `probe/v6.rs`; no tick calls them yet (R10,
task 0462).

Portability (owner 2026-12-08): macOS and Windows observers come after 1.0 (tasks 0404-0411). Until
then, when the portable way costs nothing extra, new code takes it: Linux-only calls (netlink,
nl80211, `/proc`, `/sys`, socket options) stay inside `lw-sense` and `lw-check`; model, core and
surfaces use no Linux-only types; a signal that a host may not give is optional, and its absence
means unknown, never good.

`scripts/check-portable.sh` (the job `portable` on GitHub, and the device CI) proves only that the code
compiles for the two other systems. It runs `cargo check` with `-D warnings` on Linux, for
`aarch64-apple-darwin` and `x86_64-pc-windows-msvc`: the whole workspace except `lw-tls`, test code
included, once with `router-audit` and the test features and once with no features. It does not cover:

- a test run or a link: it finds a call that does not compile there, not a path such as `/proc/..` that is
  missing at run time (tasks 0407 and 0408 need the real systems);
- `lw-tls` and the code behind `cve` and `alerts`: `ring` needs the SDK of the target (ADR 0019, task 0612).

`cargo deny` checks the dependencies of both targets with all features (`deny.toml`).

### 3.5 Extensions (frozen until the verdict is validated)

ROADMAP "Before 1.0" freezes the RF wall model, CVE/KEV, SNMP/MikroTik and rogue DHCP. The
architecture makes the freeze real:

- The router code is one crate, `lw-router`.
  **Done in R6 and task 0213:** `crates/lw-router/src/lib.rs`, `crates/lw-router/src/audit.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-router/src/cve.rs`, `crates/lw-router/src/types.rs`. `types.rs` holds the result types
  (`RouterAudit`, `PortCheck`, `CveLookupResponse`, `CveItem`). They exist in every build, so
  the support report and the advisor never depend on a feature.
- Put each extension behind a cargo feature: `router-audit` (with `snmp2`), `cve` and `alerts`
  (both with the TLS stack). **Done in R6:** `router-audit`,
  `cve`, `alerts`. The TLS crates are optional and turn on with `cve` or `alerts` (internal
  crate `crates/lw-tls`). `lw-site`, `lw-security` and `lw-speed` are crates without a feature yet
  (open).
  Without `alerts`, `crates/lw-notify/src/off.rs` gives `run` the same API and drops the alerts.
- In 0.x all features stay on by default, so no user loses a function. Before 1.0, decide
  which features the release files have. The core build must not need the TLS stack (`rustls`, `ring`; ADR 0019).
- Rule: the core never imports an extension. An extension may read core types.

## 4. Accuracy work that the structure enables

These are behaviour changes. Each one comes **after** the refactor step that it needs, with a
golden diff that a person reviews. The state of each item follows its number.

1. **Full golden snapshots (P5).** *Done (R0).* `expect.json` holds every episode (start, end, state,
   cause), every incident with its `Finding`, the headline and the session blinds, not only
   counts. Keep the files small: drop fields that only repeat input data.
2. **Public real-pattern fixtures.** *Open: the public fixtures are synthetic; the real ones
   are local only (`testdata/golden/local-*`).* Use `scripts/make-fixture.py` to make two or three
   redacted fixtures from real nights. A person reviews each one before commit. CI runs them.
3. **Labelled nights.** *Open: no `labels.json` exists.* Each real fixture gets `labels.json`: the cause known from outside
   (router log, ISP ticket, a planned cable pull). A test prints a confusion table of
   headline layer against label. It does not fail on a miss at first; it shows the error rate.
4. **Mixed and degraded layer verdicts.** *Done (R8).* `classify::verdict` returns `Mixed` when paths fail
   at different layers, not `LineProblem` by default. A path that stays `Degraded` for a long
   time becomes a finding (quality problem), not `AllOk`. Table-driven tests for all state
   pairs.
5. **Episode onset.** *Done (R8).* Keep the 0.11.1 rule (nearest failure with 25 % share). Also store the
   onset state in the episode, so the report can say "started as X".
6. **Masking frequency.** *Open: not counted on real fixtures.* Count how often masking makes a finding inconclusive on real
   fixtures. If it is the common answer for single-path users, the report must say what to
   add (a cable, a second probe), not only "inconclusive".

## 5. Refactor order

Rules for every step:
- One step is one commit (or one pull request). Each step keeps behaviour, except where the
  step says "behaviour change".
- Before and after each step: `cargo test --locked` passes, clippy passes in CI, and the
  golden snapshots do not change. A refactor step that changes a snapshot is wrong.
- No new features during the refactor.

| Step | Work | Size | Needs | Status |
|---|---|---|---|---|
| R0 | Full golden snapshots (§4.1). Add one public real-pattern fixture (§4.2). | M | — | Done (snapshots). Open: the public real-pattern fixture. |
| R1 | `session/` loader. CLI, compare, web and support pack use it. Web gets `reclassify` parity; the line limit becomes a documented `LoadOpts` field. | M | R0 | Done. The web has no `reclassify` option. |
| R2 | `verdict/` module: `headline()` with message codes. Web, Markdown and support pack use it. | M | R1 | Done |
| R3 | Split `Analyzer::finish` into the stages of §3.1. Key episode states by `PathState`. | L | R0 | Done |
| R4 | `classify::limits`; named constants for every threshold in `classify.rs`. | S | R0 | Done |
| R5 | `check/` module merge. | S | — | Done (`lw-check`) |
| R6 | `router/` module and cargo features for extensions (§3.5). | M | — | Done |
| R7 | Split `web/api.rs` by tab. | M | R1, R2 | Done |
| R8 | Behaviour change: mixed and degraded verdicts (§4.4), onset in episodes (§4.5). Built: `Verdict::Mixed`, the `f_degraded` finding, the headline counts only network-caused attributions, `Episode::onset_state`. | M | R3, R4 | Done |
| R9 | Incremental live report; measure a 7-day session. Built: `session::LiveSession` (read positions per stream, `Analyzer::report`), the web report uses it, numbers in ROADMAP §9. | L | R1, R3 | Done. Open: the measurement on a Pi. |
| R10 | Behaviour change: IPv6 probes as additive fields of the same sample (ADR 0012; collect only before 1.0, owner D2). Probes and config: task 0228 part A; fields and tick wiring: task 0462. | L | R3 | Open |
| R11 | Replace `chrono` with `jiff` (ROADMAP §5). | M | R3 | Open |

R0 first: without full snapshots, no refactor step is safe. R5 and R6 do not touch the
analyzer, so they can run in parallel with R1–R3.

## 6. What does not change

- Pure Rust, `#![forbid(unsafe_code)]`, no subprocesses, explicit timeouts (CONTRACTS.md).
- The on-disk session format. Old sessions must stay readable; `--reclassify` stays.
- The web API shape for the UI, except new fields. TypeScript bindings stay generated.
