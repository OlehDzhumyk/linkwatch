# 0018. An incident evidence bundle is a versioned, redacted copy of the raw facts around an incident

* Status: proposed
* Date: 2026-12-09 (spec pack 0451; for tasks 0427a writer and 0427b readers)

## Context

Design 0417 section 2 (docs/design/EVIDENCE-AND-CANARY.md) and owner answer 2 (2026-12-08): when
the verdict is `inconclusive`, a person needs the raw facts around the incident in one place:
the sample window, kernel and network-service journal facts, and events. No packet capture.

Facts that limit the design:

1. The analyzer is frozen (owner 2026-12-08): no new `Verdict`, cause name, `Attribution` value
   or `HostAlertCause` value. A bundle copies facts and names; it never judges.
2. The tick loop runs no analysis (design 3.2). The live state has `LiveVerdict` and
   `VerdictTrack::outage_since` (`crates/lw-run/src/tick/verdict_track.rs`); the report verdict
   needs a `Report`.
3. ADR 0013 fixes the budget (D7), the retention of bundles (D3 rules 2, 4, 6), the protection
   of an open incident (D3 rule 2, a `watch` channel from lw-run to the store), and the `read`
   mark of unread bundles (D3 rule 6). This ADR does not change those numbers.
4. Daily summaries (ADR 0013 D6) hold the report verdict, attribution and confidence of each
   incident of a UTC day, made by the existing analyzer.
5. Journal facts come from 0423 as a template id plus typed fields; the session never holds a
   raw journal line. SSID and BSSID are in Wi-Fi lines of the session; LAN addresses are in samples.
6. The session format changes only by adding (docs/CONTRACTS.md "Session format").

## Decision

A bundle is one gzipped JSON file per trigger. It holds a **redacted copy** of the stored lines
of a time window, and no text that a person or a log wrote. The writer runs in the storage
side, never in the tick loop. The report verdict is **not** stored in the bundle: a reader joins
it from the daily summary by the incident key. So the analyzer runs in one place only.

### D1. Layout and format version

| Path | What | Writer |
|---|---|---|
| `<session>/evidence/<key>.json.gz` | one bundle | lw-store `evidence::write` (atomic: temp file, then rename) |
| `<session>/evidence/<key>.head.json.gz` | head part of an incident that is still open (D4) | same |
| `<session>/evidence/index.json` | list of bundles and skipped triggers | same; only the holder of `<data_dir>/.lock` |
| `<session>/evidence/read/<key>` | empty file: the bundle was read (ADR 0013 D3 rule 6) | any reader with write access |

1. **Key** = `<kind>-<start>` with `<start>` as `YYYYMMDDTHHMMSSZ` (UTC, whole seconds) and
   `<kind>` one of `outage`, `mark`, `report`. A second bundle with the same key gets `-2`, `-3`.
   The key has no interface name, address or text.
2. **Version.** The bundle and the index carry `v` (`EVIDENCE_SCHEMA_VERSION`, 1). The rules of
   CONTRACTS.md apply: a new field is optional; a reader ignores unknown fields; a rename, a
   removal or a new meaning needs a step of `v`; a reader skips a bundle with a higher `v` and
   says "newer bundle format". The types live in `crates/lw-model/src/model/evidence.rs` (new
   file, one `mod` and one `pub use` in `model.rs`). A compat test pins one v1 file.
3. **Read mark as a file.** A reader never rewrites `index.json`, so the writer stays the one
   writer. The retention pass counts a bundle as read when its `read/<key>` file exists (this
   refines the "index keeps a `read` mark" words of ADR 0013 D3 rule 6; the rule is the same). A CLI user with no write access gets the note "not marked as read".

### D2. Triggers (when a bundle is written)

| Kind | Trigger | Window | Written at |
|---|---|---|---|
| `outage` | a live outage ends (`VerdictTrack::outage_since` set, then cleared) and lasted at least `BUNDLE_MIN_OUTAGE_S` (5 s) | onset - 120 s to end + 60 s | end + 60 s |
| `mark` | a person's mark (docs/design/canary-mark-and-stats.md) | mark time - 120 s to mark time + 60 s | mark time + 60 s |
| `report` | the daily summary job (ADR 0013 D6) finds a report incident of that day with no bundle that overlaps it | same as `outage` | in that job, after the summary |

1. The live trigger sends `(onset, end)` from lw-run (`crates/lw-run/src/bundle_task.rs`) to the
   store on a channel. The store task waits for 60 s and then reads the day files. The tick
   loop only sends; it does no file work.
2. The `report` trigger catches what the live state missed (short incidents, incidents the
   live rule does not see). It reads day files that still exist; it never runs a second analysis.
3. A trigger that the budget refuses (ADR 0013 D7) gets an index entry with
   `status = "not_written"` and a reason code: `daily_limit`, `mark_limit`, `disk_mode`.

### D3. Content (v 1)

| Field | Content |
|---|---|
| `v`, `key`, `kind`, `session`, `generator` | format, identity, the linkwatch version that wrote it |
| `window` | `from`, `to`, `onset`, `end`; `cut`: list of `{from, to, step_s}` parts kept as aggregates |
| `samples[]` | the stored sample lines of every path in the window, redacted (D5) |
| `aggregates[]` | per path and minute (or `step_s`): ticks, bad ticks, the worst state, RTT median per layer |
| `events[]` | the stored event lines in the window: state and verdict changes, MLME, link, rtnetlink (0421), leases (0425), uevents (0424), host alerts, level changes (0431), marks (id and time only) |
| `log_facts[]` | journal template hits in the window (0423): `ts`, `template`, typed fields; never message text |
| `counters[]`, `host[]` | run counters (0422) and host samples in the window |
| `live` | the live verdict at the end of the window and the live canary health mark (0435), as recorded |
| `levels[]` | the evidence level in force over the window, from the level events (0431) |
| `not_seen[]` | each source with no data in the window: `source`, `from`, `to`, `why` (`no_permission`, `level`, `not_linux`, `not_configured`, `not_kept`, `gap`) |

1. Each section is optional. A source that the session does not hold is in `not_seen`, never
   left out with no word (a missing source is unknown, never good).
2. **Cut of a long window.** The first 10 min after the onset and the last 2 min before the end
   stay at full rate. The middle becomes aggregates with `step_s` = the larger of 60 s and
   (middle length / `BUNDLE_MIDDLE_ROWS` 720), rounded up to a whole minute. If the bundle is
   still over `BUNDLE_TARGET_BYTES` (64 KiB gzipped), `step_s` doubles until it fits, at most 4
   times; then it is written as it is and the index notes `over_target`.
3. No packets, no raw journal line, no person text (a mark note stays in the session event only).

### D4. Open incidents and retention (link to ADR 0013)

1. While an outage is open, the onset goes to the store by the `watch` of ADR 0013 D3 rule 2.
   The store protects the days from onset - 120 s, at most 3 days, until the bundle is written.
2. **Head part.** At onset + 12 min, when the outage is still open, the writer writes
   `<key>.head.json.gz`: the 120 s before and the first 10 min. So the start of a long incident
   never depends on the 3-day protection. At the end the writer joins head, middle aggregates
   and tail into `<key>.json.gz` and deletes the head file.
3. Day files of the middle that retention already removed give a `not_seen` entry `not_kept`.
4. After a crash with an open head file: at the next open the writer finishes it as a bundle
   with `window.end` = the last stored line and a `not_seen` entry `gap` to the restart.
5. Budget, share and age: ADR 0013 D3 and D7, unchanged. A bundle counts at its file length.

### D5. Redaction at write time

| Item | In the session | In the bundle |
|---|---|---|
| Journal line | never (0423 stores template hits) | template id and typed fields only |
| SSID | Wi-Fi lines | removed |
| BSSID | Wi-Fi lines, MLME events | `ap1`, `ap2` ... per bundle, in order of first appearance (roams stay visible) |
| LAN address, gateway address, MAC | samples, events | role only: `self`, `gateway`, `dns_router`, `lan` |
| Public target and ISP hop address | samples | role only: `internet`, `isp_hop`, `dns_public` |
| Host name, domain, connection name, USB serial | not stored (0423, 0424, 0425) | not stored |
| Mark note | `Mark` event | not copied: `mark_id` and time only |

1. One function makes the copy: `crates/lw-store/src/evidence/redact.rs`. A test plants a known
   SSID, BSSID, LAN address and note in a session and reads every byte of the bundle.
2. Interface names (`wlo1`, `eth0`) stay: the person needs them, and the pack rules already
   treat them as not private.

### D6. Readers

All readers use one loader, `crates/lw-session/src/evidence.rs` (lw-session is the only session
loader). It returns `EvidenceView` = the bundle + the report part. **Report part:** the daily
summary outage row (ADR 0013 D6) whose time range overlaps the bundle window and shares a path;
its `verdict`, `attribution`, `confidence`, and the masking reasons (one new optional field
`blinds` in the outage row of the daily summary, a list of `BlindCause` codes; 0427a adds it,
additive, no `v` step). When no summary exists yet:
"report verdict not made yet" and the live verdict of D3. The join is the one rule, in that file.

| Reader | What |
|---|---|
| CLI | `linkwatch evidence [<session>] [<key>] [--format text\|json]`. No key: a list of the bundles of the session (key, kind, start, length, paths, read, status). No session: the newest. `--format` default `text`. Exit 1 when the session or key is not found. New `cli.txt` lines only. |
| Web | `GET /api/sessions/{id}/evidence` (list) and `GET /api/sessions/{id}/evidence/{key}` (one bundle as `EvidenceView`). The web token rule of every route applies. The Sessions view opens the "Evidence" panel from an incident row. New ts-rs types, new `api-fields.txt` lines only. |
| Pack `admin` | the bundles of the listed incidents, as written (already redacted) |
| Pack `isp`, `landlord` | per incident: start, end, layer per path; for log facts only `template` and `ts`. `--evidence` adds samples and events, and for log facts still only `template` and `ts` |

1. The pack code reads `EvidenceView`; it does not open bundle files.
2. A reader that opens a bundle writes its `read/<key>` file (D1 rule 3). The pack marks the
   bundles it includes.

## Hard cases

| Case | What happens | Why |
|---|---|---|
| Incident still open at retention time | Days from onset - 120 s are protected (ADR 0013 D3 rule 2, max 3 days); the head file holds the start after 12 min (D4 rule 2); a removed middle is `not_kept` | The start is the most useful part; the protection stays bounded |
| Evidence level lowered while a bundle is written | The writer reads only stored lines, not the live config. The level events in the window give `levels[]`; journal facts after the drop are absent and `not_seen` says `level` for that span | The bundle shows what was recorded, with no race against the config |
| Clock steps inside the window | The window uses the stored `ts`; the `ClockJump` event is in `events[]`; a day file of the "future" is read as any other | Same rule as the session reader |
| Crash during a write | The temp file is not renamed; the trigger stays pending in the index and runs again at the next open | Atomic rename; no half bundle |
| Two triggers for the same incident (live and `report`) | The `report` trigger skips an incident that an `outage` bundle overlaps | One bundle per incident |

## Consequences

* Good: a person keeps the raw facts of an incident after day files go (ADR 0013 retention).
* Good: no second analysis and no verdict in the file; the report part comes from one join.
* Good: the bundle holds no SSID, BSSID, address, journal text or note, so an `admin` pack
  carries no more private data than the redaction allows.
* Bad / cost: a new file kind, a new index, one new channel from lw-run to the store.
* Bad / cost: the report part needs the daily summary; for up to about 24 h a bundle shows the
  live verdict only.
* Bad / cost: roles replace addresses, so a person cannot see which internet target failed by
  address (the role and the target order stay).

## Alternatives considered

* Store the report verdict in the bundle: needs an analysis at write time (a second analyzer
  run, against design 3.2) or a rewrite of the file later.
* Store raw addresses and mask them in the pack: the bundle outlives day files and is copied
  by hand; redaction at write time is the brief rule.
* One file per day with all bundles: a read mark and an age per bundle get hard.

## Owner questions

1. **Triggers.** a) Recommended: `outage`, `mark` and `report` (D2). b) `outage` and `mark`
   only. Reason for a: the live rule misses short incidents; the `report` trigger needs no new rule.
2. **Addresses in the bundle.** a) Recommended: roles only, also for public addresses (D5).
   b) Keep public target addresses, roles for LAN only. Reason for a: one simple rule; the ISP
   hop address can name the provider and the area.
3. **Minimum outage for a bundle.** a) Recommended: 5 s (`BUNDLE_MIN_OUTAGE_S`). b) 60 s, as
   `alerts.min_outage_s`. Reason for a: short drops are the hard cases; 5 MB per day bounds the cost.
4. **Read mark.** a) Recommended: a `read/<key>` file (D1 rule 3). b) A `read` field in
   `index.json` that only the service writes (the CLI then never marks a bundle read).
   Reason for a: the CLI is a reader too, and the index keeps one writer.
