---
id: 0519
title: "Daily canary use: one guide section for alerts, Bad now, statistics and digest"
status: done
priority: p2
size: s
depends:
branch: t3/task-0519
---

## Why

Journey audit J1 (task 0517, gap G2). After install and start, `docs/INSTALL.md` ends at "read
the report". It has no step for daily use: no `[alerts]` (ntfy) setup, no "Bad now" mark (web
button and `linkwatch mark`), no Statistics view, no `[alerts] digest`. README and
`docs/FEATURES.md` do not name the mark, the Statistics view or the digest. The commented
example `examples/linkwatch.toml` has no `digest`, `evidence.level`, `daily_max_age_days`,
`bundle_max_age_days` or `bundle_share_pct` line. A person finds these features only in the
CHANGELOG. Kind: docs, plus one test. Model: Sonnet.

## Done when

- [x] `docs/INSTALL.md` gets a section "Daily use" after step 7, with numbered steps: set up
      ntfy (`[alerts] enabled`, `webhook_url`, `lang`, `min_outage_s`), see a push arrive (the
      way of task 0520, or the restart push if 0520 is not merged), press "Bad now" or run
      `sudo linkwatch mark`, open the Statistics panel (Sessions tab), turn on `digest`.
- [x] The section says that a view-only guest cannot mark (design `canary-mark-and-stats.md` §1)
      and that today shows in the statistics only after the UTC day ends (until task 0522).
- [x] README "Feature Matrix" and `docs/FEATURES.md` name the mark, the Statistics view and the
      digest, each with one line.
- [x] `examples/linkwatch.toml` has a commented line with a reason for each key of
      `testdata/compat/config-keys.txt`.
- [x] A test in `crates/lw-config` reads `testdata/compat/config-keys.txt` and fails when a
      key is not in `examples/linkwatch.toml` (as `key =` or `# key =`). It is red on master
      (`digest` and the other keys above are missing).
- [x] CHANGELOG `Unreleased`.

## How to check

`cargo test -p lw-config` on the CI host. Delete the `digest` line from
`examples/linkwatch.toml`: the new test fails. A grep for `Bad now`, `Statistics` and `digest`
in `docs/INSTALL.md` finds the new section.
