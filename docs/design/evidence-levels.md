# Evidence levels `basic`, `diagnose`, `deep` (spec for task 0431)

Status: built (0431; the journal reader: 0423; the trace of level `deep`: 0226). Open: the path MTU probe at each level (0643).
This file stays the contract of the levels. Section 9 is history.
Approved by the owner 2026-12-09 (every owner question: answer a, the recommended one; spec pack 0451).
Source: docs/design/EVIDENCE-AND-CANARY.md section 7.2 (levels) and section 6 (owner answer on
journal access: option a). Task: [tasks/done/0431-evidence-levels.md](../../tasks/done/0431-evidence-levels.md).

## 1. Frame

- A level is permission, privacy and load. It is not the measurement `profile` (rate), and it is
  not the canary (the always-on mode, design 0417 frame).
- The level changes what the session **records**. It never changes a verdict rule, a cause or
  an attribution. The analyzer reads the recorded facts as today; a missing source is "not
  seen" (unknown, never good).
- `diagnose` means one thing only: the journal reader of 0423 (template hits). Owner answer
  2026-12-08, option a: the unit gets `SupplementaryGroups=systemd-journal` only at `diagnose`.
  `ProtectKernelLogs=yes` and `PrivateDevices=yes` stay.

## 2. What each level reads

| Level | Reads, in addition to the level below | Permission | Stored private data | Load |
|---|---|---|---|---|
| `basic` (default) | probes, link, Wi-Fi, rtnetlink (0421), counters (0422), sentinels (0424), leases (0425), bundles of the sample window (ADR 0018) | none beyond today's unit | no free text | today plus < 1 % CPU (each collector measured its own cost) |
| `diagnose` | journal reader (0423): kernel transport and the unit allow-list | group `systemd-journal` (unit drop-in) | template ids and typed fields; never a line | journal poll every 10 s, bounded entries per poll |
| `deep` | on top of the configured level: trace on an incident (0226 collection), station details every 1 s, survey every 2 s, host samples every 5 s, scan every 600 s | as the configured level | as the configured level | higher, time-limited (max 72 h) |

1. **The one table in code.** `crates/lw-config/src/evidence.rs` holds `EvidenceLevel` and one
   function `EvidenceLevel::sources() -> SourceSet`. Collectors and `check` ask this function;
   no other file names a level.
2. **`deep` keeps the measurement keys.** `deep` does not change `probe_ms`, `probe_timeout_ms`,
   `dns_s`, `tcp_s`, `/targets` or `/interfaces` (`MEASUREMENT_KEYS`,
   `crates/lw-run/src/session_choice.rs:19`). So `deep` never splits the session and never
   changes the tick of the analyzer. It raises only the non-measurement intervals above.
3. **Faster wins; off stays off.** For each `deep` interval the run takes the faster of the
   config value and the `deep` value. A config value of 0 (off, for example `scan_s = 0`,
   `crates/lw-config/src/config.rs:101`) stays 0: `deep` never turns on a source the person
   turned off.
   (Design 0417 7.2 said "profile `detailed`"; see owner question 2.)

## 3. Config key

```toml
[evidence]
level = "basic"   # "basic" | "diagnose"
```

1. New struct `Evidence` in `crates/lw-config/src/evidence.rs`, one new field
   `evidence: Evidence` with `#[serde(default)]` at the end of the config struct
   (`crates/lw-config/src/config.rs`, append-only). `deny_unknown_fields` as the other tables.
2. `level = "deep"` in the config file is refused with a `fix:` line: `deep` is time-limited
   and set only at run time (section 5).
3. New `config-keys.txt` lines: `evidence.level`, `evidence.level = "basic"`,
   `evidence.level = "diagnose"`.

## 4. `linkwatch level` (CLI)

| Command | Who | What it does |
|---|---|---|
| `linkwatch level` | any user who can read the config | prints the configured level, the level in force, the end time of `deep`, and each source that is "set, not met" |
| `sudo linkwatch level basic` | root | writes the key; removes the drop-in; tells the person to restart |
| `sudo linkwatch level diagnose` | root | writes the key and the drop-in; tells the person to restart |
| `linkwatch level deep --hours N` | root or user `linkwatch` (writes in the data dir) | writes the runtime file (section 5); no restart |
| `linkwatch level deep --off` | as above | removes the runtime file; the configured level returns |

1. New `cli.txt` lines only (`level`, `level <1>`, `level --hours`, `level --hours args=1`,
   `level --hours default=48`, `level --off`, the values). The command lives in
   `src/cli/level.rs`; `src/cli/mod.rs` gets one `enum Command` line.
2. **Write of the key.** The CLI changes one line and keeps every other line and comment:
   1. If the file has an `[evidence]` table with a `level = ...` line, it replaces that line.
   2. If the file has no `[evidence]` table and no `evidence.` key, it appends
      `[evidence]` and `level = "..."` at the end.
   3. Any other shape (inline table, dotted key, two tables) is refused: the CLI prints the two
      lines to add by hand and changes nothing.
   4. It writes a temp file in the same directory, loads it with the real config loader
      (`lw-config`), and renames it only when the loader reads the new level. File mode and
      owner stay as they were.
   This is a bounded line edit, not a TOML parser; the real loader is the check (owner
   question 1).
3. **Drop-in.** Path `/etc/systemd/system/linkwatch.service.d/50-evidence-diagnose.conf`,
   mode 0644, owner root. Content, exactly:

   ```ini
   # Written by `linkwatch level diagnose`. Remove with `linkwatch level basic`.
   [Service]
   SupplementaryGroups=systemd-journal
   ```

   The CLI never runs `systemctl` (no subprocesses). It prints:
   `sudo systemctl daemon-reload && sudo systemctl restart linkwatch`.
   The packaged template is `deploy/linkwatch.service.d/50-evidence-diagnose.conf` (0431 owns
   `deploy/linkwatch.service.d/**`); the CLI writes the same bytes (a test compares them).
4. Not root for `basic` or `diagnose`: exit 1 with "run with sudo"; nothing is written.
5. The web UI cannot write as root. It shows the level in force, the "set, not met" items and
   the exact command to copy. It can set and end `deep` (owner role only, section 5).

## 5. `deep` at run time

1. **Runtime file** `<data_dir>/evidence-level.json`: `{"v":1,"level":"deep","until":"<UTC>",
   "set_by":"cli"|"web","set_at":"<UTC>"}`. Written atomically by the CLI or by
   `POST /api/level` (body `{"hours": N}` or `{"off": true}`, owner role only: a `View` guest gets 403 from the guard (docs/design/web-pairing.md §8;
   ADR 0017), and `web.view = "open"` gives no POST; body limit 256 B).
2. `N` is 1 to `DEEP_MAX_HOURS` (72); default 48. A larger value is refused, not cut.
3. `deep` needs free disk of at least `DEEP_MIN_FREE_BYTES` (1 GiB) above `min_free_bytes`. When
   free space falls below it, `deep` ends early and the end event says `low_disk`.
4. **One pure rule:** `effective_level(configured, runtime_file, now) -> (EvidenceLevel,
   Option<until>)` in `crates/lw-config/src/evidence.rs`. A file with `until` in the past, a
   higher `v`, or a parse error gives the configured level; the run then deletes the file.
5. **The run** (`crates/lw-run/src/level_task.rs`) reads the file at start and every 10 s
   (mtime check), arms one timer at `until`, and switches the deep intervals on and off. No
   work in the tick loop beyond reading the new intervals.
6. A restart during `deep` keeps `deep` until `until` (the file is in the data dir).

## 6. Recorded events (additive)

One new `EventKind` variant `EvidenceLevel` (serde tag `evidence_level`), last in the enum
(`crates/lw-model/src/model.rs`, append-only). Fields:

| Field | Type | Meaning |
|---|---|---|
| `level` | `basic` \| `diagnose` \| `deep` | the level in force from now |
| `configured` | `basic` \| `diagnose` | the config key |
| `until` | time, optional | end of `deep` |
| `why` | `start`, `config`, `runtime_set`, `runtime_end`, `runtime_off`, `low_disk` | the reason |
| `not_met` | list of source codes, optional | sources of the level that the run could not open (it tries each at start and at each change) |

1. The run writes one event at start and one at each change. Older readers read
   `EventKind::Unknown`. New `session-fields.txt` lines only.
2. The bundle (ADR 0018 D3 `levels[]`) and "not seen" lists read these events, not the live
   config.

## 7. The check line

`linkwatch check` gets one item from `crates/lw-check/src/evidence_level.rs`. `check` is another
process (under sudo it is root and can always read the journal), so it does not test its own
access. **Source:** the last `evidence_level` event of the live session (its `level` and
`not_met`), and the presence of the drop-in file. With no live session (service stopped):
`WARN evidence level <configured>: not known, linkwatch is not running`.

| State | Line |
|---|---|
| `basic`, all sources met | `OK evidence level basic` |
| `diagnose`, last event has no `not_met` | `OK evidence level diagnose (journal)` |
| `diagnose`, last event has `not_met = ["journal"]` | `WARN evidence level diagnose: set, not met (journal not readable)` and `fix: sudo linkwatch level diagnose, then restart` |
| `deep` in force | `OK evidence level deep until <local time>` |
| drop-in present, key `basic` | `WARN evidence: journal group present, level basic` and `fix: sudo linkwatch level basic` |

1. The item is never `FAIL`: a level that is not met reduces evidence, not measurement. It is
   not a readiness code (the readiness levels of `crates/lw-check/src/readiness.rs` do not
   change).
2. Each source that is not met is "not seen" in the session and in each bundle.

## 8. Hard cases

| Case | What happens |
|---|---|
| Level lowered while a bundle is written | The bundle writer reads stored lines only; the level event in the window marks where journal facts stop (ADR 0018 hard cases) |
| `deep` file with `until` in the past at start | the configured level; one level event `runtime_end`; the file is deleted (test of 0431) |
| `diagnose` set, unit not restarted | `check` says "set, not met"; the session records `not_met = ["journal"]` |
| The person edits the drop-in by hand | the run records `not_met` from its own open of the journal; `check` reads that event, not the file |
| Clock steps during `deep` | `until` is wall time: a forward step ends `deep` early. Against a back step the run also ends `deep` after 72 h of CLOCK_BOOTTIME from the first read in this boot |
| Two `deep` requests | the newer file replaces the older; one level event |

## 9. Owner questions

1. **How the CLI writes the key.** a) Recommended: the bounded line edit of 4.2 with a check
   by the real loader. b) Add the `toml_edit` crate. c) The CLI prints the lines; the person
   edits the file. Reason for a: no new dependency, every comment stays, the loader is the check.
2. **What `deep` changes.** a) Recommended: only the non-measurement intervals and the trace
   (2.2); no session split. b) Profile `detailed` as design 7.2 says; this changes `probe_ms`,
   so each `deep` start and end makes a new session (`session_choice`). Reason for a: one
   session per canary, the same tick for the analyzer.
3. **Maximum and default of `deep`.** a) Recommended: max 72 h, default 48 h. b) Max 24 h.
   Reason for a: playbooks P2, P6 and P8 ask for 48 h.
4. **Who may set `deep`.** a) Recommended: root or user `linkwatch` from the CLI, and the web
   UI for the owner role (not a `View` guest, not open view). b) CLI only. Reason for a: the canary user often has only a phone.
