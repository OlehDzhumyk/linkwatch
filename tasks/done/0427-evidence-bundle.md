---
id: 0427
title: Incident evidence bundle: ADR, writer, budget, reader in web UI, CLI and support pack
status: done
priority: p1
size: l
depends: 0326,0419,0423
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 2, gap G5. Owner 2026-12-08: kernel log + network service journal + raw sample window.
When the verdict is `inconclusive`, a person has no raw facts around the incident in one place.
Day files can go by retention (0326). Model: Opus (format, disk budget, pack privacy).
Kind: feature; ADR first. Split into two branches if one round is not enough: (1) ADR and writer,
(2) readers.

## Done when

- [x] An ADR (or the 0326 ADR) fixes the bundle format (versioned, additive), window (120 s before, 60 s after; long incidents cut), budget (64 KB target, 5 MB per day, share of the retention budget) and retention.
      Evidence (2026-12-13): docs/adr/0018-evidence-bundle.md; window constants BEFORE_ONSET_S 120 and AFTER_END_S 60 in crates/lw-store/src/evidence/limits.rs:11-12.
- [x] The storage task writes `<session>/evidence/<incident-key>.json.gz` after an incident closes plus 60 s; nothing in the tick loop. Content: sample window, log facts (0423), events, verdict and blinds, "not seen" list; rtnetlink, counters, sentinels and leases when present.
      Evidence (2026-12-13): crates/lw-store/src/evidence/write.rs and crates/lw-run/src/bundle_task.rs; tests crates/lw-store/src/evidence/write_tests.rs (the `Decisions` section says how the tick loop stays free of file work).
- [x] Web UI "Evidence" panel in Sessions; `linkwatch evidence <session> [<incident>] [--format text|json]`.
- [x] Support pack: `admin` gets the bundles; `isp` and `landlord` get a short time line, and from log facts only the template id and the time, also with `--evidence`.
- [x] Test that fails on master: a pack test plants a known string as the note text of a mark and as the SSID in a bundle that also holds a log fact; the `isp` and `landlord` pack output (all formats, also with `--evidence`) never holds that string, and holds the template id and time of the log fact.
- [x] Tests: budget (network-caused bundles kept first), window cut, "not seen" list; no golden change.
      Evidence (2026-12-13): budget: write_tests.rs:56 and crates/lw-store/src/retention/bundles_tests.rs; window cut: write_tests.rs:91 (13 min outage joins its head file); not seen: write_tests.rs:195 and :144. No golden change: `git log --grep=0427 -- testdata/golden` is empty.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
      Evidence (2026-12-13): process rule of the wave A merge order; wave A is merged and no 0427 change needed a line moved (not re-audited line by line).
- [x] Owned files: crates/lw-store/src/evidence/**, crates/lw-run/src/bundle_task.rs, crates/lw-session/src/evidence.rs, crates/lw-support-report/src/**, crates/lw-web/src/**, src/web/ui/**, src/cli/evidence.rs, docs/adr/**, docs/CONTRACTS.md, tasks/0427-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs
      Evidence (2026-12-13): a file list, not a check.

## How to check

Full CI on the CI host; local golden check; UI check and build; privacy review of a pack.

## Decisions

Part a (branch of 0427a), where ADR 0018 does not settle a point:

- The key time is the onset (D1 rule 1); a second key in the same second gets `-2`, `-3`.
- `network_caused(verdict, health)`: the verdict is the live verdict of the last failing tick
  (the verdict "at the end" of the outage, not the `all_ok` after it). `all_ok` or a not healthy
  canary gives `false`; a health `unknown`, or a verdict with no single layer (`mixed`,
  `single_path`, `unknown`), gives absent (kept first). Readiness and host alert times come from
  the recent live events (`EVENTS_KEPT`); an older readiness is not known.
- `host_stalled` counts over the ticks from the first failing tick to the clear (end + 60 s).
- The bundle task is a struct in the tick loop (`bundle_task::BundleTask`), fed by the open-incident
  step: no own tokio task. The store does the file work on a blocking task from the writer's
  maintenance step (`retention::Runner::tick`), also with retention off.
- A trigger waits in a memory queue that the retention pass reads as protected until its
  `pending` entry is in the index (D4 rule 2). Protected days are marked as held days of the pass.
- Aggregates: `not_ok_ticks` (states other than `ok` and `unknown`) and `top_not_ok` (the most
  frequent of them, the first on a tie), not "bad ticks" and "worst state" of D3: the store judges
  no state, and `classify::is_bad` counts `degraded` as not bad.
- In the middle span, `events` and `log_facts` stay whole; samples, Wi-Fi, scan, counters and host
  lines are dropped there (the aggregates stand for the samples).
- An empty section gives a `not_seen` entry `gap`; `levels` gives `not_configured` (no level
  event on this base); a day file removed by retention gives `not_kept`.
- The head file is used only when the day files of the head part are gone; its `apN` names can then
  differ from the rest of the bundle.
- The age of a `pending` entry for `PENDING_MAX` counts from `to`. The day limit is 5 MiB.
- A recovered head file (stopped run) takes its paths from the interfaces of its samples and ends at
  the last stored line before the restart, with a `gap` to the restart.
- The role `lan` covers private, link-local and CGNAT addresses.
- `lw-store` `evidence::valid_key`: letters, digits and `-` only, so a key from a request never
  names another file. `mark_read` makes the dirs when they are missing (older sessions).

## Part a2 (not in branch 0427a)

- The `mark` trigger (task 0428) and the `MARK` day limit.
- The `report` trigger of the daily summary job (D2 rule 2).
- The report part, `report_state` and late entries (D2 rule 4), with the catch-up of
  `daily_task.rs`.
- ts-rs types of `EvidenceView` and the readers of part b (web, CLI, pack).

## Decisions, part b (branch 0427b)

- The one loader is `lw_session::evidence` (`EvidenceView`, `views`, `mark_read`); the reader JSON
  bodies (`Evidence*Body`) live there too, so the CLI and the web give the same fields.
- The layer per path is the most frequent not-ok state in [onset, end] of the samples and
  aggregates (a tie: the first by name); the entry paths first. No bad state gives `null`.
- `mark_read(.., make_dirs)`: the web Owner makes the dirs (the service may run without them on an
  old session); the CLI and the pack pass `false` (D1 rule 3) and print a note.
- An `admin` pack marks every bundle it gives as read (D6 rule 2), after the pack is built: the CLI
  always, the web only for the Owner role. A failed mark is a log line or a note, never a failed read.
- Review r1 f4 (coordinator): a pack carries only the bundles of the incidents it lists (D6). An
  `outage` or `report` entry belongs to a table row when its window overlaps the row and its paths
  name the row's path; a `mark` when its time is in the row (no `MARK_NEAR_S` reach yet). Only these
  bundle files are opened.
- Review r1 f2: the ticket text reserves the room of the evidence part before it fits the incident
  rows. Reason: the "N of M shown" line stays true, and the incident order of the text stays as it is.
- Review r1 f3: a bundle file that cannot be opened is `malformed` (log line); one bad file never
  fails a list or a pack.
- The CLI with one argument: a session name first, else a key of the newest session.
- `isp`/`landlord`: start, end, layer per path, log fact template id and time; `--evidence` adds
  samples (`ts`, `iface`, `state`) and events (`ts`, `type`) only, each value shape-checked.

## Decisions, part a2 (branch t3/w94-b7)

- The match rule and the `report` trigger rule are in `lw_session::evidence::report_part` (the
  session service): lw-store runs no rule, lw-run imports no lw-session (the binary installs
  `run::EvidenceHook`). The incidents are the daily summary `outages[]` (no second analysis).
- The summary keeps no masking codes, so `report.blinds` stays empty for now.
- `network_caused` from the report attribution uses `Attribution::is_network_caused` and
  `is_observer` (the one rule): network-caused `true`, observer `false`, inconclusive absent.
- An incident is open at job time when it is cut at the day end and the live watch onset, or the
  onset of a head file, is from 120 s before its start to the end of the day.
- Late days come from the index (`evidence::late_days`); the scheduler adds them to the missing
  days of each look, so a late entry waits at most about `IDLE_LOOK` (1 h) after its day is ready.
  A late step that fails counts as a try (at most 3 per session). A day with a summary of a newer
  format is not queued (this build must not write over it).
- A `report` trigger goes only to the store of the live session; the report parts of an older
  session are still filled.
- The `mark` trigger of the run (send at mark time + 60 s) waits for task 0428 (the mark intake);
  the store side (window, `-2` key, day limit) is done.
- Round 2 (task 0428): the run side is `lw_run::mark_intake` (the `Due` queue sends the trigger at
  mark time + 60 s, outside the tick loop; a late mark with its window before the session start
  sends none).
