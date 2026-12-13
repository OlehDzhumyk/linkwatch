---
id: 0520
title: "Alerts: a test push and a check line, so a person knows that ntfy works before an outage"
status: blocked
priority: p2
size: s
depends:
branch: t3/task-0520
---

## Why

Journey audit J1 (task 0517, gap G3). A person sets `[alerts]` and then has no way to see that a
push arrives. The first push comes at the first outage of `min_outage_s` or more, or as a host
alert. A wrong topic, a wrong `bearer_token` or a blocked port gives only a journal line
(`alert delivery failed`, `crates/lw-notify/src/on.rs`). `linkwatch check` has no `alerts` line
(run 2026-12-13: alerts on, no line). Design `docs/design/canary-mark-and-stats.md` §2.3 table
says that `check` warns for "digest set, alerts off"; no code does it. Kind: behaviour (additive
CLI flag and check line). Model: Sonnet.

## Done when

- [ ] `docs/INSTALL.md` "Daily use": step 2 names the new test push (it now says there is none); `--ago` says "seconds, 0 to 3600" (review 0519 r1 f1); "every key with its default" says "example values" (f2); the `bundle_share_pct` note says only read bundles are deleted and 0 is valid (f3, `examples/linkwatch.toml`).
- [ ] `linkwatch check` prints one `alerts` line: `info` when off; `ok` with the host of
      `webhook_url` (never the path or the token) when on; `WARN` with a `fix:` line for
      `digest` not `off` while `enabled = false`.
- [ ] One command sends one test push with the configured URL, token and `lang` and prints
      the HTTP result (for example `sent: 200` or `failed: 401 Unauthorized`). The worker picks
      the name inside the CLI rules (`testdata/compat/cli.txt` only grows), for example
      `sudo linkwatch check --alert-test`. It never prints the URL path or the token.
- [ ] A failed test push exits non-zero.
- [ ] Tests: a fake HTTP server that answers 200 and one that answers 401; the 401 case fails
      when the command prints `sent`. A check line table row for each of the three states.
- [ ] `docs/INSTALL.md` (the section of task 0519, or step 4 when 0519 is not merged) names
      the command. EN and natural UK texts of the check line. CHANGELOG `Unreleased`.

## How to check

`cargo test` on the CI host. Change the fake server to answer 401 while the code prints `sent`:
the test fails. Run `check` with `digest = "weekly"` and `enabled = false`: one `WARN alerts` line.
