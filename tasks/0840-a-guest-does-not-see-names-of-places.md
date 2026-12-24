---
id: 0840
title: "A guest does not see names of places and session labels"
status: done
priority: p1
size: s
depends:
branch: t3/task-0840
---

## Why

A guest of the web page sees where in the home each session was measured: `strip_session_entry` and `strip_meta` keep `point` and `label`,
and `strip_site` keeps the names of buildings, floors and points. The owner decided on 2026-12-24: hide them.
The owner of linkwatch sees them as before. The page of the guest changes in the UI pass (0808, 0813); this task is the API.

## Done when

- [x] For each reader that is not the owner: no place name and no session label in the list of sessions, in one session, the report, the comparison, the live state, the live stream, the events, the support pack and the site plan. The brief starts with a table of all answers that hold such a name.
- [x] The field has a neutral value or is absent, and two different places can still be told apart. The choice and the reason are in the report. The session id also holds the id of the point: decide it and say it.
- [x] A test asks each route as a guest, with a name that occurs nowhere else, and finds it in no answer. It is red without the change. A new route without a decision fails the test or the compile.
- [x] The page of a guest works with the new answers: no script error, no empty button. No new layout.
- [x] The doc comments of the strip functions, `docs/FEATURES.md` and `CHANGELOG.md` say it.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-web/src/**`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/FEATURES.md`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0840-*.md`

## Follow-ups

- `docs/ARCHITECTURE.md` (the list of the `lw-web` files) does not name `guest_names.rs` and `guest_places.rs`.
- A link `#sessions/<stored id>` that the owner sends to a guest does not open. The UI could make the link with the time stamp only (UI pass, 0808 or 0813).
- The free-text rule keeps a name of fewer than 3 characters, a common word (`router`, `room`), another case or an inflected form, and a text that is one lower-case word.
