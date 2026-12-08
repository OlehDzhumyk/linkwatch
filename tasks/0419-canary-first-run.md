---
id: 0419
title: First run without config edits: token on first start, linkwatch url, check and baseline card in the web UI
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 3-5, gap G2, owner question 3.
Today the person edits the config with `nano`, writes a web token by hand, starts the service by
hand, and runs a long `check` command. No useful sentence comes for hours. Uses the first-screen
spec of 0270. Model: Opus (install behaviour and token handling). Kind: feature.

## Done when

- [ ] Owner answer to question 3 written in the task (start on install or not).
- [ ] On the first start without `[web] token`, a token is made (16+ chars of `A-Z a-z 0-9 _ -`), kept in the data dir with mode 0600, never logged in full.
- [ ] `linkwatch url` prints the local and LAN links (LAN only when `listen` allows it).
- [ ] The service runs the preflight at start; the web UI shows its result in a first-run card with the `fix:` lines.
- [ ] After 15 min the card shows a baseline per path in plain words (EN, UK), from the existing report, no new rule.
- [ ] `packaging/check-deb.sh` and `docs/INSTALL.md` match the new behaviour; security review of the token path.
- [ ] Owned files: src/main.rs, src/cli/**, crates/lw-run/src/**, crates/lw-web/src/**, src/web/ui/**, packaging/**, deploy/**, docs/INSTALL.md, CHANGELOG.md, tasks/0419-*.md

## How to check

Full CI on the CI host; Docker install test of the `.deb`; UI check and build (commit dist).
