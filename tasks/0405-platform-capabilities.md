---
id: 0405
title: After 1.0: session records which signals the platform gives; missing signal is unknown, never good
status: doing
priority: p3
size: m
depends:
branch: t3/task-0405
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. A Mac or Windows host gives fewer signals (no nl80211 retries, beacon loss, MLME events, USB resets). The session must say which signals the platform gives, and the analyzer must treat a missing signal as unknown (masking), never as good. Else an observer fault can be blamed on the network. Kind: behaviour change (session format: additive meta field; spec with the owner yes first).

## Done when

- [ ] Spec with the owner yes (session meta field, analyzer masking rule). Draft: `docs/design/platform-signals.md`, decisions D1 to D5 are open. No code before the yes.
- [ ] A row: a session without Wi-Fi retry data cannot clear the observer; the finding is inconclusive, not network. (Spec 4.3: no attribution rule reads retries; the signal that decides is `driver_reset`.)
- [ ] Unknown against absent is decided for the types that cannot say "not read": `LinkState`, `Link6`, `IfaceRole`, `Traffic`, and readers that return a list (`docs/design/platform-seam.md`, section 4).
- [ ] Old sessions load and give the same result (Linux capability set by default).
- [ ] Build items 1 to 7 of the spec (section 8), one branch each, after the yes. Each item names its own files.
- [ ] Owned files: `docs/design/platform-signals.md`, `tasks/0405-*.md`

## How to check

Full CI; for 0407-0411 also a run on the real platform.

