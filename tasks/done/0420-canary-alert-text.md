---
id: 0420
title: Alert text with headline and blame (EN, UK) and the same outage alert in the web UI
status: done
priority: p1
size: m
depends: 
branch: t3/w27-0420
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 6 and 3.2, gap G3. Owner 2026-12-08: alerts go to the web UI and ntfy
only; no digest in alerts (the statistics view is 0429).
`crates/lw-run/src/tick/outage_alert.rs:25` sends "linkwatch outage: wifi_problem": a code,
English only, no blame. The tick has a `LiveVerdict` only; `verdict::headline` needs a `Report`.
Source of the text: one live-only rule in `verdict` (`crates/lw-core/src/verdict/live_only.rs`)
makes the headline from a `LiveVerdict` alone. `Basis::headline` (`crates/lw-core/src/verdict/mod.rs:139`)
uses the same rule for its live part, so the report and the alert say the same words. The web
cache is out of reach (lw-web depends on lw-run) and is not used. Never build a report in the
tick. Model: Sonnet. Kind: feature. First task of the UI chain.

## Done when

- [x] The outage alert title and body carry the headline sentence and the attribution (network to blame, how sure) in the language of a new optional `[alerts] lang = "en" | "uk"` (additive key, C4).
- [x] The host-stall alert keeps its rule (names the host, not the network).
- [x] The web UI shows the same outage alert (banner while open, an entry in the event list), EN and UK.
- [x] Test that fails on master: a Wi-Fi outage alert with `lang = "uk"` has the Ukrainian text of the live-only headline for that live verdict, not the code `wifi_problem`; `Basis::headline` with the same live verdict gives the same sentence.
- [x] No analysis in the tick loop: the alert path calls only the live-only rule.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-run/src/tick/outage_alert.rs, crates/lw-core/src/verdict/live_only.rs, crates/lw-notify/src/**, crates/lw-web/src/**, src/web/ui/**, tasks/done/0420-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; UI check and build.

## Decision (layer of the text, 2026-12-08)

lw-run cannot import lw-support-report (a surface), so the Ukrainian headline words move to
`crates/lw-core/src/verdict/text.rs` (`text::Lang`, `text::localized`, `ROUTER_NOT_EXCLUDED_UK`).
lw-support-report keeps `i18n::headline_text` as a thin call (`SupportLang` to `text::Lang`) and
re-exports the constant; no sentence is copied. The English words stay where the rule that picks
the code makes them (`Headline::text`): `localized(En, h)` is `h.text`, so English has one place
too and no wording changes. The live-only rule goes to `verdict/live_only.rs`: the sentence a
`LiveVerdict` gives with no report facts. `explain_with` calls the same function for its live
part (stall sentence, one-path sentence), so `Basis::headline` and the alert say the same words.

## State table (hard cases)

| Case | Alert (ntfy) | Key | Urgent | Web UI |
|---|---|---|---|---|
| Host stalled, verdict failing >= `min_outage_s` | stall headline (`live_host_stalled`): host first, layer "not confirmed"; blame: measuring host | `outage:<v>:host_stalled` | no | banner: host stalled, not the network |
| Then a real outage after the proof gate (task 0371) | layer headline; blame: network | `outage:<v>` (own key: the stall cooldown does not hold it) | yes | banner changes to the network alert |
| Verdict changes during the cooldown (300 s) | no second alert: the alert stays open (`sent_for`) until recovery; the notifier cooldown is per key | unchanged | - | banner keeps the first alert; the event list has one entry |
| One-path layer (ADR 0010) | one-path sentence (`single_*`), ends with "router itself is not excluded" (EN, UK) | `outage:<v>` | yes | same sentence |
| Live verdict `Unknown` | no alert (`failing()` is false; the live-only rule gives `None`) | - | - | no banner |
| Recovery (`AllOk` after an open alert) | recovery text in the alert language, repeats the headline sentence of the open alert | `outage:recovery` | no | banner closes; event entry "recovered" |
| ntfy title length | title = short prefix + who is to blame (network or measuring host), no layer name; the headline sentence, the blame line and the duration go in the body. `sanitize_hdr` keeps 180 chars (UK Cyrillic: up to 360 bytes); ntfy allows 1024 bytes and UTF-8 headers | - | - | - |
| No `[alerts] lang` | English, the same words as today's headline | - | - | UI follows its own locale |

## Resolved (coordinator, 2026-12-08)

The brief now also owns `crates/lw-run/src/tick/verdict_track.rs`, `crates/lw-run/src/tick.rs` and
`crates/lw-live/src/lib.rs`: the open alert and the last 20 alerts live in `LiveSnapshot` (empty
after a restart; the incident list is the record). A live `SinglePath` with no network incident
gets the new headline code `single_failing`. Outside the list, one line of
`crates/lw-run/src/tick/overrun_tests.rs` changed: it asserted the old network title.

## Follow-up

- ntfy shows the JSON payload as the message: `build_http_request` posts JSON to the topic URL, and
  ntfy uses a raw body as the message (out of scope for 0420).
