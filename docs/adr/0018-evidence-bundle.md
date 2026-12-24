# 0018. An incident evidence bundle is a versioned, redacted copy of the raw facts around an incident

* Status: approved by the owner 2026-12-09 (every owner question: answer a, the recommended one)
* Date: 2026-12-09 (spec pack 0451, rounds 2-4; tasks 0427a writer, 0427b readers)

## Context

Design 0417 section 2 and owner answer 2 (2026-12-08): for an `inconclusive` verdict a person needs
the raw facts in one place: samples, kernel and network-service journal facts, events. No packets.

Facts that limit the design:

1. The analyzer is frozen (owner 2026-12-08): no new `Verdict`, cause name, `Attribution` value
   or `HostAlertCause` value. A bundle copies facts and names; it never judges.
2. The tick loop runs no analysis (design 3.2). It has `LiveVerdict` and `VerdictTrack::outage_since`
   (`crates/lw-run/src/tick/verdict_track.rs`); the report verdict needs a `Report`.
3. ADR 0013 fixes the budget (D7), bundle retention and the `read` mark (D3 rules 4, 6), and the
   open-incident `watch` (D3 rule 2). This ADR keeps those numbers and adds one protected set (D4).
4. The daily summary job (ADR 0013 D6) runs the existing analyzer for each UTC day, on the
   serial low-priority queue (ADR 0013 D5 rule 8).
5. Stored lines and the session id hold private text and addresses, for example `Note` text with
   the ISP hop address (`crates/lw-core/src/analyze/hop.rs:39`). D5 lists each item and its source.
6. The session format changes only by adding (docs/CONTRACTS.md "Session format").
7. Guest rule (ADR 0017 is not on master): docs/design/web-pairing.md §8-9, roles `Owner`, `View`;
   `web.view = "open"` lets a reader with no credential GET (`crates/lw-web/src/access.rs:143`).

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

1. lw-run (`crates/lw-run/src/bundle_task.rs`) sends one message `(kind, onset, end, paths,
   network_caused)` to the store on a channel at the "written at" time of the table. `paths` =
   the interfaces with a bad state in the outage (from the tick states the task saw); empty for
   a mark. It sends the message **before** it clears the `watch` of ADR 0013 D3 rule 2. The
   store adds a `pending` entry at once (D4 rule 2), then writes. The tick loop only sends.
   lw-store (deps: lw-model, lw-sense) calls no lw-core rule; it stores the values it gets.
2. The `report` trigger catches short incidents and incidents the live rule does not see. It
   reads day files that still exist; it runs no second analysis. It **skips an incident that is
   still open** at job time: `cut_at_end`, and the `watch` (ADR 0013 D3 rule 2) holds an onset at
   or before the end of the match day, or a `.head` file or a `pending` entry overlaps it. The live trigger writes that one later.

**Index entry** (`index.json` = `{v, entries: [...]}`):

| Field | Type | Meaning |
|---|---|---|
| `key`, `kind` | string | D1 rule 1 |
| `from`, `to` | time | the window |
| `onset` | time | outage onset; mark time `at` for a mark. Its UTC day is the match day (rule 4) and the D7 count day (rule 6) |
| `paths` | list of interface names | path input of the match (rule 4); empty for a mark |
| `status` | `pending` \| `written` \| `not_written` | state of the file |
| `reason` | code, optional | for `not_written`: `daily_limit`, `mark_limit`, `disk_mode`, `failed` (pending for more than `PENDING_MAX` 1 h) |
| `bytes` | u64, optional | file length when `written` |
| `written_at` | time, optional | |
| `over_target` | bool, default false | D3 rule 2 |
| `network_caused` | bool, optional | budget input of ADR 0013 D7 and D3 step 4.3 (rule 3) |
| `report` | object, optional | the report part (rule 4) |
| `report_state` | `not_made` \| `made` \| `no_incident` | rule 4; `not_summarized` is derived by the reader (rule 5) |

3. **`network_caused`.** Caller: the lw-run bundle task at end + 60 s, over the ticks it saw from
   onset to end + 60 s. `true`: the live verdict at the end names a network layer and the 0435
   live health mark is healthy (no `host_stalled` tick; no `HostAlert` from `HOST_NEAR_BEFORE_S`
   (30 s) before the onset to `HOST_NEAR_AFTER_S` (15 s) after the end, the constants of
   `crates/lw-core/src/analyze/stages/windows.rs:7-9`, made `pub(crate)` by 0427a). `false`: not
   a network layer, or not healthy. Absent: not known. One pure function next to the 0435 rule:
   `crates/lw-core/src/verdict/canary_health.rs` (`network_caused(live, health)`). The summary job
   later sets it from the report attribution (network `true`, observer `false`, inconclusive
   absent). **Absent counts as network-caused** (kept first); `mark` bundles are kept first (D7).
4. **Report part.** The daily summary job of the UTC day of `onset` (not of `from`: an onset at
   00:00:00-00:01:59 UTC belongs to that day, ADR 0013 D6 `outages[]` holds incidents that start
   on the day) matches each entry to one report incident:
   - `outage`, `report`: the incident with the largest time overlap with `from`-`to` whose paths
     share at least one name with `paths`; on a tie, the earliest start.
   - `mark`: the incident that contains `onset`; else the nearest one within `MARK_NEAR_S`
     (30 s, canary-mark-and-stats.md 1.3); else none. No path condition.

   It stores `report = {verdict, attribution, confidence, blinds, incident_start}`
   (existing codes) and `report_state = made`, or `no_incident`, through a lw-store call to
   `index.rs` (the one writer; lw-store runs no rule).
   **Late entries.** An entry can come after the job of its match day (an outage that ends
   after 00:10 UTC of the next day; a mark with `ago_s` or `late`). The catch-up of ADR 0013
   D6 rule 2 also takes a day that is the match day of a `not_made` entry while day files of
   that day exist (lw-store lists those days from the index). The job runs once more for that
   day and fills the report parts.
   The scheduler (`crates/lw-run/src/daily_task.rs`) queues these days after each daily job
   and at catch-up start, so a late entry waits about 24 h (at most about 48 h), not until a
   service restart.
5. Reader texts (`crates/lw-session/src/evidence.rs`): `not_made` while a day file of the
   match day exists: "report part not made yet (the next summary run fills it)"; `not_made`
   with no day file left: **not summarized** (derived by the reader, no writer), "the report
   part was not made while the data of the day was kept"; `no_incident` "the report lists no
   incident at this time". The live verdict of D3 shows in every case.
6. **D7 count day.** ADR 0013 D7 (5 MB per day) counts by the UTC day of `onset`, not the write
   day, so a catch-up of 30 old days fills 30 separate day limits.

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

### D4. Open incidents and retention (link to ADR 0013)

1. While an outage is open, the `watch` of ADR 0013 D3 rule 2 protects days from onset - 120 s
   (at most 3 days); it clears at end + 60 s. Budget, share and age: ADR 0013 D3, D7, unchanged.
2. **Added protected set.** The retention pass skips every day that a `pending` index entry
   needs (from - 120 s to `to`, at most 3 days). Pass and writer are both in lw-store under the
   lock, so no pass deletes a day between the watch clear and the write. A `pending` entry older
   than `PENDING_MAX` (1 h) becomes `not_written`/`failed` and protects nothing. A `pending` entry
   older than 1 h keeps its days while its session has a job, or while its build waits or runs
   (task 0610).
3. **Head part.** At onset + 12 min, while the outage is open, the writer writes
   `<key>.head.json.gz` (the 120 s before and the first 10 min). At the end it joins head,
   middle aggregates and tail into `<key>.json.gz` and deletes the head file. Middle days that
   retention removed before the end (outage over 3 days) give `not_seen` `not_kept`.
4. Crash with an open head file: at the next open the writer ends it with `window.end` = the
   last stored line and `not_seen` `gap` to the restart.

### D5. Redaction at write time (allow-list)

One function owns the copy: `crates/lw-store/src/evidence/redact.rs`. Each record type and each
`EventKind` has an explicit copy rule there, which names every field: a new field or kind does not
compile until it has a rule (task 0751). **A record type or kind of a newer version (`Unknown`) is
copied as `{ts, type}` only**, and so is a kind whose rule keeps nothing (`evidence_level`,
`public_addr`). The admin pack takes bundles as written; it does not run the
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
| Neighbour SSID, BSSID | scan lines | SSID removed; BSSID as `nb1`, `nb2` ...; a scan BSSID equal to an own-AP BSSID of the bundle takes its `apN` name |
| LAN, gateway, MAC address | samples, events | role: `self`, `gateway`, `dns_router`, `lan` |
| DNS server address that is neither global nor of a LAN ("this network", documentation, benchmarking, multicast, 240/4) | samples | role: `reserved` (`HostRole::of_scope`, the rule of the lease roles; task 0486 r3) |
| Public target, ISP hop address | samples | role: `internet`, `isp_hop`, `dns_public` (only a global address, `Ipv4Scope`, task 0486) |
| Interface name made from a MAC (`wlx`, `enx`, `wwx` and 12 hex digits) | every `iface` field | alias of its kind: `wifi-usb`, `eth-usb`, `wwan-usb` (task 0486) |
| Lease addresses (`LeaseHost.addr` in `LeaseInfo.server`, `LeaseInfo.dns`, `DhcpLeaseEvent.prev_server`) | `DhcpLease` events | `addr` not copied; `role` stays |
| Point, label, note of the session; session id | `meta.json`, session dir name | not stored |
| Mark note | `Mark` event | not copied: `mark_id` and time only |

1. Test (0427a): a session with a planted SSID, BSSID, neighbour SSID, LAN address, ISP hop
   note, point name, host-alert detail, mark note and a public lease server address. No byte of the bundle or of the index holds
   any of them.
2. Interface names (`wlo1`, `eth0`) stay: the pack rules treat them as not private. A name made
   from a MAC is the exception (task 0486): it holds the MAC, so it becomes the alias of its kind
   (`lw_model::iface_alias`). Two such names of one kind get the same alias. The index `paths`
   keep the stored name (the index is not a bundle); for a head file of a stopped run they come
   from the stored samples of the head window, and from the head samples (the alias) only when
   retention removed those day files. The cut aggregates hold the alias too. A reader (the layer
   per path, the pack incident match) compares names by alias. A push (`lw-notify` `redact`)
   uses the same function for the title and the body. The support pack (task 0490) uses it for
   the incident, point, coverage and evidence rows. One text pass (`lw_model::alias_mac_names`,
   each run of letters and digits) gives the alias in the headline, the findings, the incident
   details and all other free text of the pack, at each redaction level (`none` too). The
   `admin` pack holds each bundle as written (D6).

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
   Known cost (release security review 2026-12-10, nit 1): the mark comes from a GET. The cookie
   is `SameSite=Lax`, so a link on another site that the owner opens can mark a bundle read
   (a top-level GET carries the cookie). The harm is only the unread badge; no data leaves.

## Hard cases

| Case | What happens |
|---|---|
| Incident still open at retention time | Watch (ADR 0013 D3 rule 2), then the `pending` set (D4 rule 2), max 3 days; the head file keeps the start; a removed middle is `not_kept` |
| Level lowered while a bundle is written | The writer reads stored lines only; `levels[]` from the level events; journal facts after the drop are absent and `not_seen` says `level` |
| Clock step in the window | stored `ts` decide; the `ClockJump` event is in `events[]` |
| Crash during a write | no rename; the entry stays `pending` and runs again at open, or becomes `failed` after 1 h |
| Live and `report` trigger for one incident | the `report` trigger skips an incident that a bundle overlaps, and an incident still open at job time (D2 rule 2) |
| Outage across midnight, late mark | the entry comes after the job of its match day; the catch-up runs that day once more while its day files exist (D2 rule 4) |
| Summary deleted by `daily_max_age_days` | the report part is in the index; it stays |

## Consequences

* Good: the raw facts outlive day files and summaries; no second analysis; the allow-list fails closed.
* Bad / cost: new file kinds (bundle, head, index, read mark), one channel from lw-run to the
  store, one more protected set in the retention pass; for up to about 24 h a bundle shows the
  live verdict only; roles replace addresses; note and detail texts are not in the bundle.

## Alternatives considered

* Verdict at write time or joined at read time: owner question 2. Pack-masked raw addresses: no.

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
