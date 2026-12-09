# 0018. An incident evidence bundle is a versioned, redacted copy of the raw facts around an incident

* Status: proposed
* Date: 2026-12-09 (spec pack 0451, round 2; for tasks 0427a writer and 0427b readers)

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
   mark of unread bundles (D3 rule 6). This ADR keeps those numbers and adds one protected set (D4).
4. The daily summary job (ADR 0013 D6) runs the existing analyzer for each UTC day, on the
   serial low-priority queue (ADR 0013 D5 rule 8).
5. Stored lines hold private text: `EventKind::Note` (ISP hop address from
   `crates/lw-core/src/analyze/hop.rs:39`, the previous session name from
   `crates/lw-run/src/session_choice.rs:102`), `HostAlert.detail`, `Security.detail`,
   `TaskRestart.error`, SSID and BSSID in Wi-Fi lines, neighbour SSIDs in scan lines
   (`ScanBss.ssid`), LAN addresses in samples. The session id holds the point slug
   (`session_choice.rs:84-89`). Journal facts (0423) are template hits only.
6. The session format changes only by adding (docs/CONTRACTS.md "Session format").
7. Guest rule: ADR 0017 is not on master yet. This ADR uses docs/design/web-pairing.md §8-9: the
   role is `Owner`, `View` (guest) or none; `web.view = "open"` lets a reader with no
   credential GET (`crates/lw-web/src/access.rs:143`, `Authed(false)`).

## Decision

A bundle is one gzipped JSON file per trigger. It holds a copy of the stored lines of a time
window, **redacted at write time** by an allow-list, so it holds no text that a person or a log
wrote and no name of a place, network or provider. The writer runs in lw-store, never in the
tick loop. The **report part** (verdict, attribution, confidence, masking reasons) is stored in
the bundle's index entry by the daily summary job, which already runs the analyzer. So the
analyzer runs in one place, and the report part outlives the summary.

### D1. Layout, format version, owners

| Path | What | Writer |
|---|---|---|
| `<session>/evidence/<key>.json.gz` | one bundle | `crates/lw-store/src/evidence/write.rs` (temp file, then rename) |
| `<session>/evidence/<key>.head.json.gz` | head part of an open incident (D4) | same |
| `<session>/evidence/index.json` | one entry per trigger (D2) | `crates/lw-store/src/evidence/index.rs`, the one writer; holder of `<data_dir>/.lock` only |
| `<session>/evidence/read/<key>` | empty file: an owner read the bundle (D6 rule 2) | the service for an `Owner` request; the CLI |

1. **Key** = `<kind>-<start>`, `<start>` as `YYYYMMDDTHHMMSSZ` (UTC, whole seconds), `<kind>` one
   of `outage`, `mark`, `report`. A second key in the same second gets `-2`, `-3`. No interface
   name, address, point or text.
2. **Version.** Bundle and index carry `v` (`EVIDENCE_SCHEMA_VERSION`, 1). CONTRACTS.md rules: a
   new field is optional; a reader ignores unknown fields; a rename, removal or new meaning needs
   a step of `v`; a reader skips a higher `v` and says "newer bundle format". Types:
   `crates/lw-model/src/model/evidence.rs` (new file; one `mod`, one `pub use` in `model.rs`).
   A compat test pins one v1 bundle and one v1 index.
3. **Directories.** The run creates `evidence/` and `evidence/read/` at open, as user
   `linkwatch`, mode 0750. A CLI never creates them; when one is absent the CLI writes nothing
   and says so. So the service can always delete files in them (retention, ADR 0013 D2 rule 4).
4. **Read mark as a file.** No reader rewrites `index.json`. The retention pass counts a bundle
   as read when `read/<key>` exists (this refines the words "index keeps a `read` mark" of
   ADR 0013 D3 rule 6; the rule is the same).

### D2. Triggers and the index entry

| Kind | Trigger | Window | Written at |
|---|---|---|---|
| `outage` | a live outage ends (`VerdictTrack::outage_since` set, then cleared), at least `BUNDLE_MIN_OUTAGE_S` (5 s) | onset - 120 s to end + 60 s | end + 60 s |
| `mark` | a person's mark (docs/design/canary-mark-and-stats.md) | mark time - 120 s to + 60 s | mark time + 60 s |
| `report` | the daily summary job finds a report incident of that day that no bundle overlaps | as `outage` | in that job |

1. lw-run (`crates/lw-run/src/bundle_task.rs`) sends `(kind, onset, end, live)` to the store on a
   channel. The store adds a `pending` entry at once (D4 rule 2), waits, then writes. The tick
   loop only sends.
2. The `report` trigger catches short incidents and incidents the live rule does not see. It
   reads day files that still exist; it runs no second analysis.

**Index entry** (`index.json` = `{v, entries: [...]}`):

| Field | Type | Meaning |
|---|---|---|
| `key`, `kind` | string | D1 rule 1 |
| `from`, `to` | time | the window |
| `status` | `pending` \| `written` \| `not_written` | state of the file |
| `reason` | code, optional | for `not_written`: `daily_limit`, `mark_limit`, `disk_mode`, `failed` (pending for more than `PENDING_MAX` 1 h) |
| `bytes` | u64, optional | file length when `written` |
| `written_at` | time, optional | |
| `over_target` | bool, default false | D3 rule 2 |
| `network_caused` | bool, optional | budget input of ADR 0013 D7 and D3 step 4.3 (rule 3) |
| `report` | object, optional | the report part (rule 4) |
| `report_state` | `not_made` \| `made` \| `no_incident` \| `not_summarized` | rule 4 |

3. **`network_caused`.** At write time: `true` when the recorded live verdict names a network
   layer and the 0435 live health mark is healthy in the window (no tick with `host_stalled`, no
   open host alert); `false` when the live verdict is not a network layer or the health mark is
   not healthy; absent when not known. The rule is one pure function next to the 0435 rule,
   `crates/lw-core/src/verdict/canary_health.rs` (`network_caused(live, health)`). The summary job
   later sets it from the report attribution (network = `true`, observer = `false`,
   inconclusive = absent). **Absent counts as network-caused** (kept first). A `mark` bundle is
   kept first by ADR 0013 D7 in any case.
4. **Report part.** The daily summary job of the UTC day of `from` matches each entry to one
   report incident: the incident with the largest time overlap that shares a path; on a tie, the
   earliest start. It stores `report = {verdict, attribution, confidence, blinds, incident_start}`
   (existing codes) and `report_state = made`, or `no_incident`. A day whose summary was never
   built while its day files existed gets `not_summarized`. All writes go through `index.rs`.
5. Reader texts per `report_state`: `not_made` "report part not made yet (after the daily
   summary)"; `no_incident` "the report lists no incident at this time"; `not_summarized` "the
   day was not summarized while its data was kept". The live verdict of D3 shows in every case.

### D3. Content of a bundle (v 1)

| Field | Content |
|---|---|
| `v`, `key`, `kind`, `generator` | format, identity, writer version. No session id (it holds the point slug) |
| `window` | `from`, `to`, `onset`, `end`; `cut`: list of `{from, to, step_s}` kept as aggregates |
| `samples[]` | sample lines of every path in the window, redacted (D5) |
| `aggregates[]` | per path and step: ticks, bad ticks, worst state, RTT median per layer |
| `events[]` | event lines in the window, redacted by the D5 allow-list |
| `wifi[]`, `scan[]` | Wi-Fi station and scan lines, redacted (D5) |
| `log_facts[]` | journal template hits (0423): `ts`, `template`, typed fields |
| `counters[]`, `host[]` | run counters (0422) and host samples |
| `live` | the recorded live verdict at the window end and the 0435 live health mark |
| `levels[]` | the evidence level over the window, from `evidence_level` events (0431) |
| `not_seen[]` | `source`, `from`, `to`, `why` (`no_permission`, `level`, `not_linux`, `not_configured`, `not_kept`, `gap`) |

1. Each section is optional. A source with no data is in `not_seen` (unknown, never good).
2. **Cut of a long window.** The first 10 min after the onset and the last 2 min stay at full
   rate. The middle becomes aggregates, `step_s` = the larger of 60 s and (middle /
   `BUNDLE_MIDDLE_ROWS` 720), rounded up to a minute. Over `BUNDLE_TARGET_BYTES` (64 KiB
   gzipped): `step_s` doubles, at most 4 times; then the bundle is written with `over_target`.
3. Not in v1: the design 2.1 "extra" snapshot (addresses, routes, neighbour, station at onset
   and end). The rtnetlink, lease and Wi-Fi lines of the window give the same facts as lines.
4. No packets, no journal line, no person text.

### D4. Open incidents and retention (link to ADR 0013)

1. While an outage is open, the `watch` of ADR 0013 D3 rule 2 protects days from onset - 120 s
   (at most 3 days). The watch clears at end + 60 s.
2. **Added protected set.** The retention pass skips every day that a `pending` index entry
   needs (from - 120 s to `to`, at most 3 days). Pass and writer are both in lw-store under the
   lock, so no pass deletes a day between the watch clear and the write. A `pending` entry older
   than `PENDING_MAX` (1 h) becomes `not_written`/`failed` and protects nothing.
3. **Head part.** At onset + 12 min, while the outage is open, the writer writes
   `<key>.head.json.gz` (the 120 s before and the first 10 min). At the end it joins head,
   middle aggregates and tail into `<key>.json.gz` and deletes the head file.
4. Middle days that retention removed before the end (outage longer than 3 days) give
   `not_seen` `not_kept`.
5. Crash with an open head file: at the next open the writer ends it with `window.end` = the
   last stored line and `not_seen` `gap` to the restart.
6. Budget, share and age: ADR 0013 D3 and D7, unchanged; a bundle counts at its file length.

### D5. Redaction at write time (allow-list)

One function owns the copy: `crates/lw-store/src/evidence/redact.rs`. Each record type and each
`EventKind` has an explicit copy rule there. **A kind with no rule (a later variant, `Unknown`)
is copied as `{ts, type}` only.** The admin pack takes bundles as written; it does not run the
pack `Redactor` (`crates/lw-support-report/src/redact.rs`) again, because the bundle holds
nothing that redactor masks.

| Item | In the session | In the bundle |
|---|---|---|
| Journal line | never (0423) | template id and typed fields only |
| `Note.text` (hop address, session name, advisor text) | events | not copied: `{ts, type: "note"}` |
| `HostAlert.detail`, `Security.detail`, `TaskRestart.error`, `Stop.reason` | events | not copied; typed fields stay (`alert`, `cause`, `iface`, `detector`, `severity`, `task`) |
| `WifiDisconnect.reason` text | events | not copied; `reason_code`, `by_ap`, `timed_out` stay |
| `NetworkInfo.fingerprint`, `NetworkChange` | events | `{ts, type}` only |
| SSID | Wi-Fi lines | removed |
| BSSID (own AP) | Wi-Fi lines, `Roam`, `Reconnect`, `WifiDisconnect` | `ap1`, `ap2` ... per bundle, in order of first appearance |
| Neighbour SSID, BSSID | scan lines | SSID removed; BSSID as `nb1`, `nb2` ... |
| LAN, gateway, MAC address | samples, events | role: `self`, `gateway`, `dns_router`, `lan` |
| Public target, ISP hop address | samples | role: `internet`, `isp_hop`, `dns_public` |
| Point, label, note of the session; session id | `meta.json`, session dir name | not stored |
| Mark note | `Mark` event | not copied: `mark_id` and time only |

1. Test (0427a): a session with a planted SSID, BSSID, neighbour SSID, LAN address, ISP hop
   note, point name, host-alert detail and mark note. No byte of the bundle or of the index holds
   any of them.
2. Interface names (`wlo1`, `eth0`) stay: the pack rules treat them as not private.

### D6. Readers

One loader, `crates/lw-session/src/evidence.rs`, gives `EvidenceView` = bundle + index entry.

| Reader | What |
|---|---|
| CLI | `linkwatch evidence [<session>] [<key>] [--format text\|json]`. No key: the list (key, kind, start, length, read, status, report state). No session: the newest. Default `text`. Exit 1 when not found. New `cli.txt` lines only |
| Web | `GET /api/sessions/{id}/evidence` (list), `GET /api/sessions/{id}/evidence/{key}` (one `EvidenceView`). Read rule of the report routes. New ts-rs types and `api-fields.txt` lines only |
| Pack `admin` | the bundles of the listed incidents, as written |
| Pack `isp`, `landlord` | per incident: start, end, layer per path; log facts as `template` and `ts` only, also with `--evidence` (which adds samples and events) |

1. The pack reads `EvidenceView`; it opens no bundle file.
2. **Who writes the read mark.** The web writes `read/<key>` only for a request with role
   `Owner` (today `Authed(true)`). A `View` guest and an open-view reader (`Authed(false)`) read
   and change nothing. The CLI and the pack (both run by a person with data-dir access) write it.
   Test: a guest GET and an open-view GET leave no `read/<key>` file; an owner GET makes it.

## Hard cases

| Case | What happens |
|---|---|
| Incident still open at retention time | Watch (ADR 0013 D3 rule 2), then the `pending` set (D4 rule 2), max 3 days; the head file keeps the start; a removed middle is `not_kept` |
| Level lowered while a bundle is written | The writer reads stored lines only; `levels[]` from the level events; journal facts after the drop are absent and `not_seen` says `level` |
| Clock step in the window | stored `ts` decide; the `ClockJump` event is in `events[]` |
| Crash during a write | no rename; the entry stays `pending` and runs again at open, or becomes `failed` after 1 h |
| Live and `report` trigger for one incident | the `report` trigger skips an incident that a bundle overlaps |
| Summary deleted by `daily_max_age_days` | the report part is in the index; it stays |

## Consequences

* Good: the raw facts of an incident outlive day files and summaries.
* Good: no second analysis; the report part comes from the job that already runs the analyzer.
* Good: an allow-list redactor fails closed: a new event kind leaks nothing.
* Bad / cost: new file kinds (bundle, head, index, read mark), one channel from lw-run to the store,
  one more protected set in the retention pass.
* Bad / cost: for up to about 24 h a bundle shows the live verdict only.
* Bad / cost: roles replace addresses; note and detail texts are not in the bundle.

## Alternatives considered

* Analysis at write time to store the verdict in the bundle: a second analyzer run (design 3.2).
* Join the verdict from the daily summary at read time: fails after `daily_max_age_days`, and
  for rows past `DAILY_OUTAGES_MAX` (50).
* Raw addresses masked by the pack: the bundle outlives day files and is copied by hand.

## Owner questions

1. **Triggers and the shortest outage.** a) Recommended: `outage` (from 5 s), `mark` and
   `report`. b) `outage` from 60 s (as `alerts.min_outage_s`) and `mark` only. Reason for a:
   short drops are the hard cases; the per-day 5 MB bounds the cost.
2. **Report part.** a) Recommended: stored in the index entry by the daily summary job (D2
   rule 4). b) Joined from the daily summary at read time. c) Analysis at write time. Reason
   for a: one analyzer run, and it outlives the summary; design 2.1 item 4 holds.
3. **Addresses.** a) Recommended: roles only, also public addresses (D5). b) Keep public target
   addresses. Reason for a: one rule; an ISP hop address can name the provider and the area.
4. **Read mark.** a) Recommended: a `read/<key>` file, written for the owner role and the CLI
   (D1 rule 4, D6 rule 2). b) A field in `index.json` that only the service writes (the CLI then
   never marks). Reason for a: the CLI is a reader too, and the index keeps one writer.
