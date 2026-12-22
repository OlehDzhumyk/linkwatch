# Which signals a platform gives (spec for task 0405)

Status: draft, waits for the owner's yes. No code. Task: [tasks/0405](../../tasks/0405-platform-capabilities.md).
Owner, 2026-12-22: "first the specification". Code citations are for master `31460ec1`.

## 1. Result in short

1. Today a signal that nobody reads is the same as "it did not happen". An adapter reset that macOS does
   not report becomes "network", with the confidence of Linux.
2. Each session on a limited platform stores which signals it has and which are missing, with the reason.
3. A Linux session stores nothing new. No field means "the full Linux set". Golden output does not change.
4. New rule M18: judge the outage as if the missing fault had occurred. If the fault could cover it, the
   result is `inconclusive`. If it could cover 10 % or more, the confidence goes one step down.
5. Observer Trust is never `clean` and the canary is never `healthy` while such a signal is missing.
6. In `compare`, a limited point is never proof that "this point stayed up" during its own unclear outage.

### Decisions for the owner

| # | Question | Options (recommended first) | Cost of the recommended option |
|---|---|---|---|
| D1 | What does an old linkwatch do with a Mac or Windows session? | **a) Lines of a limited session have `v` 2; an old reader skips them and says so.** b) `v` stays 1; an old reader reads the session as Linux. | Old versions show no data for such a session. The writer picks `v` per run. Task 0405 says "additive meta field"; the field is additive, the version step is extra. |
| D2 | A short outage that a missing signal could explain | **a) `inconclusive`.** b) `network`, `low`. | A Mac with one path reports many short outages as `inconclusive`. A second path, the router log or a second point resolves them. |
| D3 | An outage longer than the missing fault can last | **a) One step down (high, medium, low, `inconclusive`) while the fault could be 10 % or more of the outage; then no change.** b) One step down at any length. c) As a), but `low` stays `network`, `low`. | An outage of more than 10 minutes keeps the confidence of Linux, and names the missing signal. Reason: a reset that Linux does see gives the same confidence there. If you want no equal confidence at all, take b): then a lone Wi-Fi path never blames the network while the router is silent. |
| D4 | How does `LinkState` say "not read"? | **a) `Sample.link` becomes optional.** b) A marker field in `LinkState`. | At most about 50 lines in 21 files (tests not counted) change. The compiler finds each one. Needs D1 a). |
| D5 | Linux with a missing permission (`not_seen permission`) | **a) No change now; a separate task uses M18 for it.** b) Include it here. | On Linux this gap stays open until that task. With b) Linux results change. |

## 2. The signals

**How to read the table.** "Yes" means that the platform has a documented source. It does not mean that
linkwatch reads it, or that somebody ran it. "Not known" means that no source was checked.

- `S`: seen in the macOS SDK headers or manual pages of the development Mac.
- `W`: declared in the `windows-sys` 0.52 bindings. A declaration does not prove that a driver fills the value.
- `T7`, `T8`: named by task 0407 or 0408.

Paths are below `crates/lw-core/src/analyze/`, unless they start with `crates/`.

### 2.1 Host signals: they clear or blame the observer

| Signal | Read at | Linux | macOS | Windows | Rule that uses it |
|---|---|---|---|---|---|
| `suspend` | `stages/facts.rs:128` | yes | yes, with a new clock (S, note 1) | not known (note 2) | suspect Suspend, at most 30 s (`attribution/limits.rs:30`) |
| `driver_reset` | `stages/facts.rs:129` | yes | no source found (note 3) | not known | suspect DriverReset, at most 60 s (`limits.rs:37`) |
| `throttling` | `stages/facts.rs:135` | yes, when temperature or the Pi flags are read | yes, `thermalState` (S); its meaning for probe delay is not known | not known | suspect Throttling, 15 s (`limits.rs:19`); Trust |
| `low_memory` | `stages/facts.rs:139` | yes | not known | not known | suspect LowMemory, 15 s (`limits.rs:21`) |
| `power_save` | `stages/facts.rs:141` | yes | no in the CoreWLAN headers (S) | not known | suspect PowerSave, 2 ticks (`limits.rs:52`); M4; Trust |
| `clock_jump` | `stages/facts.rs:146` | yes | yes (wall and monotonic clock, S) | yes (same method) | suspect ClockJump, 5 s (`limits.rs:23`) |
| `clock_sync` | `stages/facts.rs:158` | yes | `ntp_adjtime` exists (S); whether it is true there is not known | not known | M6; Trust `t_ntp`; clock warning of `compare` |
| `traffic` (own load) | `ingest/record.rs` | yes | yes, `if_data64` (S) | yes, `MIB_IF_ROW2` (W) | suspect SelfTraffic, 30 s (`limits.rs:17`); Trust |
| `cpu` | `stages/observer.rs:13` | yes | yes, `host_statistics` (S) | yes, `GetSystemTimes` (W) | finding; Trust `t_cpu` |
| `temperature` | `stages/observer.rs:16` | yes | not known | not known | finding |

Our own scan, our own speed test and late ticks come from linkwatch itself. They are not platform signals.

1. macOS `CLOCK_MONOTONIC` continues while the system is asleep (`clock_gettime(3)`). linkwatch takes
   `boot - monotonic` as the sleep time (`crates/lw-run/src/tick/timing.rs:40`), and `boot_ns` is `mono_ns`
   outside Linux (`crates/lw-clock/src/lib.rs:20`). So the present code never sees a sleep on a Mac.
   `CLOCK_UPTIME_RAW` stops in sleep. Until task 0407 uses it, `suspend` is missing on macOS.
2. `boot_ns` is `mono_ns` there too. Task 0408 must give a real boot clock first (`platform-seam.md` §9).
3. A changed interface index shows that an adapter went away. A reset that keeps the index does not show.
   IOKit has a "service terminated" notice (S). Whether a Wi-Fi reset sends it is not known.

### 2.2 Path and Wi-Fi signals: they show where the network failed

| Signal | Read at | Linux | macOS | Windows | Rule that uses it |
|---|---|---|---|---|---|
| `link` (present, up, carrier, address, gateway) | `crates/lw-core/src/classify.rs:37` | yes | yes (T7) | yes (T8) | path state; "no link" coverage |
| `link_events` (carrier loss) | `stages/facts.rs:154` | yes | yes, `RTM_IFINFO` (S) | not known | cause "cable side" |
| `wifi_signal` | `stages/facts.rs:164` | yes | yes (S, T7) | yes (W, T8) | M3; headline `wifi_weak` |
| `wifi_channel` | `stages/facts.rs:150` | yes | yes (S, T7) | yes (W, T8) | causes "channel switch" and "roam"; bands in `compare` |
| `wifi_id` (SSID, BSSID) | `crates/lw-core/src/compare.rs` | yes | yes, with location permission (S, T7) | yes, with location permission on Windows 11 (T8) | network match of `compare`; roam |
| `wifi_busy` | `stages/facts.rs:165` | when the driver gives it | no in the CoreWLAN headers (S) | not known | M1 |
| `wifi_retries` | `detect.rs:337` | when the driver gives it | no in the CoreWLAN headers (S) | declared (W: `ullRetryCount`); driver support is not known (note 4) | finding `f_retries`; pack; no attribution rule |
| `wifi_beacon_loss` | `detect.rs:347` | when the driver gives it | no in the CoreWLAN headers (S) | not known | finding; task 0600 |
| `wifi_disconnect` (who ended it) | `stages/facts.rs:145` | yes | link change only, no reason (S) | an event is declared (W); the content is not known | cause "AP side"; it excludes scan, power save and own traffic |

The router log and the router API are network sources. The configuration decides them, not the platform.

4. Task 0405 says that Windows gives no retries. The Windows declarations have a retry counter. Task 0408
   must try it on a real adapter. Until then the signal is missing there.

### 2.3 Later readers

Task 0600 adds readers for `scan_external`, a soft driver reset, `power_source`, `vpn_route`, station rate,
disconnect reason and public address. Each new reader adds three things in the same branch: a signal name, a
row in this table, and a line in the M18 table (section 4). For macOS and Windows all of them are "not known".

## 3. The stored field

### 3.1 Shape

`SessionMeta.signals: Option<SignalSet>`, not written when `None`. Example in `meta.json`:

```json
"signals": {
  "platform": "macos",
  "given": ["link", "link_events", "traffic", "clock_jump", "cpu", "wifi_signal", "wifi_channel"],
  "missing": {
    "driver_reset": "platform", "power_save": "platform", "suspend": "not_built",
    "wifi_retries": "platform", "wifi_id": "permission"
  }
}
```

- `platform`: `linux`, `macos`, `windows`; another value reads as `other`.
- `missing` gives the reason. `platform`: the OS has no source. `not_built`: this version does not read it.
  `permission`: the OS refused. `no_device`: the host has no such part. Another value reads as `other`.
- **A signal in neither list is missing, with the reason `other`.** A later analyzer can read a signal that an
  old Mac session did not know. A list of only the missing names would show that signal as given.
- An unknown name in a list is ignored.

### 3.2 The event for changes

`meta.json` is written once, and a continued session keeps it. One session can hold runs of several versions.
So the same set is also an event, `EventKind::Signals(SignalSet)`:

1. After `start`, in each run on a limited platform.
2. At each change: a permission is given or taken away, or a source starts or stops.
3. After `start` of a Linux run, only when the session already holds a limited set. The event has the full set.

The analyzer uses the newest event at or before a time. With no such event it uses the meta field. A signal
is given for an outage only if it was given for the whole near window, from 30 s before the start to 15 s
after the end (`stages/windows.rs:7`).

Three existing places need the event:

- `keeps_event` (`ingest.rs:52`), or the stages never see it.
- `crates/lw-session/src/kept.rs`: the set that was true at the cut stays when old days are deleted.
- The allow-list of the evidence bundles (`crates/lw-store/src/evidence/redact.rs`). The set has no private data.

### 3.3 Who writes it, and how old and new meet

| Case | Result |
|---|---|
| Writer | `open_store` (`crates/lw-run/src/session_run.rs:269`) from one function of `lw-sense` for each OS |
| Linux, new version | writes no field and no event (one exception: 3.2, item 3) |
| Old session, new reader | no field and no event: the full Linux set, the same result as today |
| Limited session, old reader, D1 a) | each line has `v` 2: skipped, and the report says "a newer linkwatch reads them" (`crates/lw-session/src/acc.rs`) |
| Limited session, old reader, D1 b) | the field and the event are ignored: a Mac outage reads as on Linux, with a wrong confidence |

With D1 a) `readable(v)` accepts 1 and 2. Linux continues to write 1, so an old reader still reads Linux
sessions of a new version. The rule is "`v` 2 when the set of the run has a missing signal". The old reader
does not check `v` in `meta.json`; it lists the session, as `docs/CONTRACTS.md` requires.

## 4. The masking rule M18

### 4.1 What exists, and what is new

- **Used again:** `apply_masking`, `Blind`, `Inconclusive`, the suspects with their time limits, `SessionBlind`.
- **`not_seen` is not sufficient.** It says that one event stream is closed (kernel log, manager, lease, uevent,
  rtnetlink). It has no entry for a value that is polled, such as power save. The analyzer reads none of it
  today. Its `why` maps to the reason: `permission` to `permission`, `not_linux` to `platform`.
- **New:** `BlindCause::SignalMissing`, and the test "could the missing fault explain this outage?".

### 4.2 The test for one incident

M18 looks at an incident whose attribution blames the network (`Attribution::is_network_caused`). It takes
each missing host signal of section 2.1 that has a suspect. It makes the suspect as if the signal had fired,
with the present time limit, and grades it with the present code (`attribution/grade.rs:40`).

1. **Excluded: no change.** One of these is true:
   - The router or the internet answered in the bad ticks (`proves_beyond_router`,
     `crates/lw-core/src/classify/evidence.rs:185`). Then the adapter and the host worked. This does not
     exclude own traffic, because own traffic can fill the line.
   - The existing test `contradicts` (`attribution/network.rs:30`) says so. Examples: the router log shows the
     fault; another path failed too, for a fault of one adapter.
2. **The fault could cover the outage** (`covers`, `grade.rs:61`): `inconclusive`, confidence `low` (D2).
3. **The fault could be 10 % or more of the outage** (`MIXED_RATIO`): the confidence goes one step down. Below
   `low` comes `inconclusive` (D3).
4. **Less than 10 %:** no change of the result. A fault that Linux sees gives the same answer there. The
   incident still names the missing signal.

With several missing signals, the strictest result wins, and one line names all of them.

| Missing | Path | `inconclusive` up to | One step down up to | Excluded by |
|---|---|---|---|---|
| `driver_reset` | each path | 60 s | 600 s | router answered; other path failed; router log; cable side |
| `suspend` | each path | 30 s | 300 s | router answered; router log |
| `traffic` | each path | 37.5 s | 300 s | another path without own traffic failed too; AP side; router log; cable side |
| `throttling`, `low_memory` | each path | 18.75 s | 150 s | router answered; other path failed; router log; cable side |
| `clock_jump` | each path | 6.25 s | 50 s | router answered; router log |
| `power_save` | Wi-Fi only | 2 ticks | none | router answered; other path failed; AP side; router log; cable side |

The limits come from `attribution/limits.rs`: a suspend and a reset must cover all of the outage, the others
80 % of it (`OBSERVER_RATIO`).

**A second path that stayed good does not cancel M18 for an adapter fault.** A good Ethernet path does not
show that the Wi-Fi adapter was well. So M18 must not use the `independent` test of M1 and M3
(`attribution/blinding.rs:16`).

### 4.3 Missing network signals

| Missing | Result |
|---|---|
| `wifi_busy`, `wifi_signal` | M1 or M3 cannot fire. On a limited platform a Wi-Fi incident without independent evidence, and not proved beyond the router, gets a blind for Router and Line. The attribution comes from 4.2. |
| `wifi_disconnect`, `link_events` | Less evidence, so the confidence is lower with no new rule. |
| `wifi_retries`, `wifi_beacon_loss` | The finding is absent. The report says "not read", not "0". No attribution rule reads them. |
| `clock_sync` | Unknown, as today (`None`). Not synchronized is not assumed. |

The task row "without Wi-Fi retry data the finding is inconclusive" is not true as a rule about retries: no
attribution rule reads them, and many Linux drivers do not give them. A Linux result would change. The signal
that clears the Wi-Fi adapter is `driver_reset`. A session without it passes the row through 4.2.

### 4.4 The rest of the result

- **Origin:** an incident that M18 makes `inconclusive` has the origin `unknown`. Today `origin_of`
  (`stages/facts.rs:64`) gives `network` to each `inconclusive` incident, and also when host samples exist.
- **Availability:** the time stays bad, because the path did fail. A note says that some of it can be the host.
- **Observer Trust:** at least `caution`, with the new reason `t_signals_missing`. No new trust level.
- **Session line:** one `SessionBlind` names the missing signals. It names Wi-Fi signals only if the session
  has a Wi-Fi path.

### 4.5 Examples

| Outage on a Mac without `driver_reset` | Linux, no reset seen | macOS |
|---|---|---|
| Wi-Fi 20 s, router silent, no second path | network, low | inconclusive |
| Wi-Fi 20 s, Ethernet good | network, medium | inconclusive |
| Wi-Fi 5 min, Ethernet good | network, medium | network, low |
| Wi-Fi 5 min, router silent, no second path | network, low | inconclusive (D3 c: network, low) |
| Wi-Fi 1 h, Ethernet good | network, medium | the same, and the missing signal is named (D3 b: network, low) |
| Wi-Fi 20 s, router answers, internet does not | network | the same: the adapter carried the answers |
| Wi-Fi and Ethernet 20 s together, `suspend` given | network, high | the same |
| Wi-Fi and Ethernet 20 s together, `suspend` missing | network, high | inconclusive: a sleeping host loses both |

## 5. Types that cannot say "not read"

### 5.1 `LinkState` (`crates/lw-model/src/model.rs:51`)

Outside Linux a read gives the default value, which means "the interface is absent". On Wi-Fi this is an
outage. On another role it is "no link", which hides an outage.

| Option | Stored format | Old reader | Risk |
|---|---|---|---|
| **a) `Sample.link: Option<LinkState>`** (recommended with D1 a) | `null` when not read; Linux lines do not change | skips the line as newer | none hidden: the compiler shows each reader |
| b) marker `unread: true` in `LinkState` | new field, only when true | reads "absent": a false outage | a reader that forgets the marker makes a false outage |
| c) `Option<bool>` for each field | `null` in fields | cannot read the line | many states without a meaning |

With D1 b) only option b) is possible, because an old reader needs the field.

One failed part (interface, address or route) makes the whole link "not read". The path state is then:

1. The internet or DNS probe answered: the normal state from the probes.
2. The probes failed: `Unknown`. It is not an outage and not good. It counts as `no_result` in the coverage.
3. An unread tick in an outage does not end the outage as a recovery.

An `Unknown` tick still counts as good in the hour rows today (`not-measured-time.md` §2, item 3). The first
source of such ticks must correct this. A platform that can never read `link` cannot measure the path, and
`run` refuses to start there.

### 5.2 The other types

| Type | Today | Recommended | Stored format |
|---|---|---|---|
| `Link6` (`model/ipv6_fields.rs:67`) | empty value | No type change. No verdict reads it. A signal name `ipv6` in the set says it. | none |
| `IfaceRole` (`model.rs:31`) | an unread role is `Other` | `detect_role` returns `Option`. A path with no role is not measured, and a note names it. The configuration can give the role. | none. A new stored value `unknown` makes an old reader drop the line. |
| `Traffic` (`crates/lw-sense/src/counters.rs:16`) | a failed read is 0 bytes | `Option<u64>` in memory and in `rx_delta`, `tx_delta`. Linux continues to write a number. | `null` only in a line with `v` 2. With D1 b): a marker. |
| Readers that return a list or text (`crates/lw-sense/src/link.rs:104`) | a missing file is an empty list | `Option` or `Result` in memory | none |
| `IfindexWatch` (`crates/lw-sense/src/sys_other.rs`) | "not read" after a known index is "gone", a false adapter reset | "not read" has its own value and never means "gone" | none |

## 6. `compare`

Today only network-caused episodes make a cluster (`crates/lw-core/src/compare/cluster.rs:50`). A session that
measured but has no such episode is "unaffected". With M18 alone, a shared outage of Linux and Mac would become
"only the Linux point failed, local Wi-Fi". This is a wrong network answer. So M18 needs these rules in the
same release. File names in this section are in `crates/lw-core/src/compare/`.

1. A limited point with an M18 incident at the time of a cluster is never "unaffected". It is also no good path
   for `one_path::reconcile` (`one_path.rs:47`).
2. The points are on the same network: the limited point joins the cluster. The failure of the other host is
   independent evidence. An M18 incident cannot start a cluster.
3. The network match is not sure: the limited point takes no part in that cluster.
4. Only limited points failed together: `not_confirmed`, with its own text. Two hosts can sleep at one time.
5. A limited point that did not fail stays a good witness. Its probes answered.
6. A point with M18 incidents shows its numbers, but it is not ranked best or worst
   (`best_worst.rs:17`). Linux takes observer outages out of availability; a limited point cannot.
7. One finding for each limited point names its missing signals. A missing `clock_sync` gives a clock
   warning; today `None` gives none (`crates/lw-core/src/compare.rs:265`).
8. Without `wifi_id`, the network match uses the gateway and the subnet. The result is at most "likely".

The report of the Mac session does not change. Only the comparison uses the second point.

An M1 or M3 incident on Linux has the same "unaffected" defect today. A correction changes Linux results, so it
is a separate task.

## 7. Surfaces

| Surface | Change |
|---|---|
| Headline | No new verdict. The sentence "n incident(s) could not be attributed" exists (`crates/lw-core/src/verdict/mod.rs:339`), but only with no network incident. |
| Markdown | Trust reason, session limit line, and the blind in the outage table. "Not read" for missing Wi-Fi counters. |
| Support pack | Warning `signals_missing`; readiness at most `medium`. "Observer excluded: 0" and "power save off" are not listed as facts when the signal is missing (`crates/lw-core/src/pack_rules/ruled_out.rs:27`). |
| Web UI | Texts for the new blind, reason and signal names in `locale_en.ts` and `locale_uk.ts`; `report.ts:215` shows session blinds already. Bindings and `dist`. |
| Advisor | A row in `removed_by` and `BLINDS` (`crates/lw-core/src/advisor/escalate.rs:86`). Advice: add a second path, the router log or a second point. No advice about a setting that was not read. |
| Alerts, Now view | The canary mark is `Unknown`, never `Healthy`, when a signal with a host alert is missing. The text "Canary health unknown." exists (`crates/lw-core/src/verdict/alert_text.rs:110`). |
| Daily summary | Trust and blinds are stored by name, so no format change. |
| Evidence bundle | The `signals` event. An unknown canary keeps the bundle first, as for network outages (`crates/lw-core/src/verdict/canary_health.rs:152`). |
| Web API, guest view | The guest view lists each meta field (`crates/lw-web/src/api/guest_view.rs:235`): show the set. |

Entry points: `run` writes the set. CLI reports and the web API read it through the one session loader. The live
monitor uses it for the canary mark only; live has no confidence value.

## 8. Build items

Each item is one branch and passes CI alone. No platform writes the set before item 7, so items 1 to 6 change no
real session. Synthetic sessions test them.

| # | Item | The row that fails without it |
|---|---|---|
| 1 | Model: `SignalSet`, meta field, event, `readable(2)`, bindings. `docs/CONTRACTS.md`, ADR 0022, a frozen compat file. | A signal in neither list reads as missing. A meta without the field reads as the full set. A `v` 2 line loads. |
| 2 | `lw-sense`, memory only: `Option` for the role, lists and index watch. | An unread index after a known one makes no adapter reset. |
| 3 | `Sample.link` and the traffic deltas are optional; the classifier and the coverage use them. | Unread link and failed probes: no outage, and not good time. Unread link and good probes: `ok`. |
| 4 | Analyzer: the set over time, M18, origin, Trust, session line, `kept.rs`. `INCIDENT-ATTRIBUTION.md` §10, `ANALYSIS-MAP.md`. | Each row of 4.5. A Linux session with no field: the same result. A permission lost at 12:00: an outage at 11:00 is judged as before. |
| 5 | `compare`: rules 1 to 8 of section 6. | Linux and Mac fail together: `shared`, not `local`. |
| 6 | Surfaces of section 7, in English and Ukrainian. | Missing `driver_reset`: the canary is `Unknown`, and the pack does not say "observer excluded". |
| 7 | Writer: a set for each OS in `lw-sense`; `lw-run` writes the field, the event and `v`. | A run with a limited set writes `signals` after `start` and `v` 2. A Linux run in a Linux session writes neither. |

Items 4, 5 and 6 are in one release. Tasks 0407 and 0408 come after item 7. They remove the refusal of `run`
(`crates/lw-run/src/lib.rs:284`) for their OS.

Golden files: no item changes one. Items 3 and 4 also need the local-Docker check with the local fixtures.

## 9. Invariants

| Question | Answer |
|---|---|
| Does a Linux session give the same golden output? | Yes by design: no field, no event, `v` 1, and M18 needs a missing signal. Items 3 and 4 must prove it. |
| Can an old session be read? | Yes. No field means the full Linux set. `v` 1 stays readable. |
| Can a missing signal read as good? | In a limited session, no: neither list means missing, Trust is not `clean`, the canary is not `healthy`. An old reader with D1 b): yes. |
| Can an observer fault be blamed on the network because a signal is missing? | In a limited session, no for the part that the fault could cover: `inconclusive` or a lower confidence. The confidence of Linux stays only if evidence excludes the fault, or if the fault is less than 10 % of the outage. On Linux with a missing permission: yes, as today, until the task of D5. |

## 10. Hard cases

| Case | Behaviour |
|---|---|
| The platform gives the signal, the permission is missing | Limited platform: `missing` with `permission`, and M18 uses it as any missing signal. Linux: the `not_seen` event as today (D5). |
| A signal starts in the middle of a session | An event at that time. An outage before it, or with a near window across it, is judged without the signal. |
| A session moves between versions | On a limited platform each run writes its own set after `start`. A session of Linux runs only has none: the full Linux set. |
| A session folder moves from Linux to a Mac and continues | The first Mac run writes its event. The time before it keeps the Linux rule. |
| The folder moves back to Linux | The Linux run writes the full set as an event (3.2, item 3). An old Linux version does not, so its time keeps the limited set: less confidence, no wrong blame. |
| A Linux host without Wi-Fi | No field and no change. |
| A Mac without Wi-Fi | Wi-Fi signals are `no_device`. They blind no Ethernet path, and the session line does not name them. |
| Retention deletes the day with the event | `kept.rs` keeps the set that was true at the cut. |

## 11. Not verified

- Nothing ran on a macOS or Windows observer. No probe, permission or service was tried.
- The macOS sources come from SDK headers and one manual page. Not checked: values, access from a `launchd`
  service, and the location permission of a service.
- The Windows sources come from Rust declarations and from task 0408 only.
- The share of outages that M18 makes `inconclusive` was not measured. Item 4 should count it: run the local
  sessions with a macOS set, and give the owner the number before the release.
- The time limits of M18 are the engineering estimates of Linux. The reset time of a Mac or Windows adapter is
  not known. If it is longer than 60 s, the limit of that platform must be longer.
- Whether a second network adapter or the router log is common on a Mac or Windows host is not known. It decides
  how often M18 has a result other than `inconclusive`.
