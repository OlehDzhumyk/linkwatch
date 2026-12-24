---
id: 0799
title: "Damaged or missing data does not give \"healthy with no drops\""
status: todo
priority: p1
size: m
depends: 0769
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23). Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
D9, D10. The coordinator repeated it: a session of 25 h with a Wi-Fi outage of 300 s. Only the 300 lines of the outage damaged, or the `.gz` of the day empty or gone: "All monitored paths are healthy with no drops recorded." With a missing file there is no sign at all. Unknown data is shown as a good result.

## Done when

- [ ] The first sentence says that a part of the session cannot be read, and how much time it is. No `all_ok_clean` in this case. The limit for "a part" is a named constant with its reason; one cut last line after a power loss stays normal.
- [ ] A day without a file inside the session is seen. Control: a day that retention deleted, and a time when the monitor did not run, keep their own texts.
- [ ] Lines of a newer format have their own text, not "damaged".
- [ ] A cut `.gz` counts the lost time, not "1 malformed lines". The text does not say that the monitor was not running.
- [ ] Each surface: CLI, Markdown, web page, support pack, comparison (such a session confirms nothing), alerts.

## How to check

Each box is a test, red without the change. The checks of AGENTS.md "Verifying".

Files you own: `crates/lw-session/**`, `crates/lw-store/src/read.rs`, `crates/lw-core/src/{analyze,verdict}/**`, `crates/lw-support-report/**`, `src/web/ui/**`, `docs/FAILURE-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0799-*.md`
