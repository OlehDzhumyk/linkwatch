---
id: 0696
title: "API of the device history: the yes, the list, delete, hide; nothing for guests"
status: todo
priority: p1
size: l
depends: 0694
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 3.3, 5, 8, 8.1 and 8.2. No layout work: the page comes in the UI pass. The texts of sections 5, 6.3 and 8.2 go into both locale files.

## Done when

- [ ] The routes of section 8.2 with the rights of section 8. The table of rights is a table test and a new state table in `caller.rs`, with "everyone", an old cookie, `?token=`, a locked and an open server.
- [ ] The yes needs a host request and the `seen` of now: 409 after a change of the network, the kind, the options or the warning (test).
- [ ] Tests `a_guest_never_gets_the_device_history`, `the_support_pack_has_no_device_history`, `the_live_answers_have_no_device_history`. Each first proves that the owner gets the four values.
- [ ] Each answer has `Cache-Control: no-store`. The answer to a delete comes after the write; a failed write is an error that says "NOT deleted".
- [ ] `gen` changes after each action, also after "delete all" and a restart (test).
- [ ] A label with control or format characters is refused; a label with `<` comes back as it is, as JSON text.
- [ ] The bindings are generated. The texts are in English and natural Ukrainian.

## How to check

The tests; `npm run check` and `npm run build`; the checks of AGENTS.md "Verifying".

Files you own: new `crates/lw-web/src/api/devices.rs`, new `crates/lw-web/src/device_history_tests.rs`, `crates/lw-web/src/api/mod.rs`, `crates/lw-web/src/lib.rs`, `crates/lw-web/src/caller.rs`, `crates/lw-run/src/frontend.rs`, `src/web/ui/src/api/**` (generated), `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0696-*.md`
