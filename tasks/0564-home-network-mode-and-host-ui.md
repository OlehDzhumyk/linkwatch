---
id: 0564
title: Home network mode and a UI on the host (mockup first)
status: done
priority: p2
size: l
depends:
branch: t3/0564-design-spec
---

## Why

Owner 2026-12-20: in a home network (not a public one) the UI must not ask for confirmations again and again. The host must also have a UI of its own, so that a person with a laptop or computer can open it and give approvals there.

## Done when

- [x] A mockup (Opus) shows the home mode: how a network becomes "home", what then needs no confirmation, what still needs one, how to leave the mode.
- [x] The mockup shows the UI on the host and the approval of a new device there.
- [x] The mockup names what changes against ADR 0014 (token, listen on the home network) and ADR 0016 (pairing).
- [x] The owner approves the mockup. Only then: a spec and code tasks.
- [x] The owner approves the spec `docs/design/home-mode.md` and its 3 questions as recommended (2026-12-21, §10). ADR 0021 is `accepted`; tasks 0565-0576 can start.

## How to check

The owner reviews the mockup. No code in this task.

## Owner decisions (2026-12-21)

The owner approved the mockup. Mockup and notes: `.git/handover/mockup-0564/` in the main checkout.

1. A new device at home gets in once, with a code. "Home" never gives access. Changed the same day by 5.
2. The host UI is opened with a one-time link from `sudo linkwatch web open` (new command).
3. A full-access device gets its own key, which can be revoked alone. This needs a new ADR.
4. When the host is not at home, the ordinary rules apply.
5. At home the owner can choose full access for every device on the network, without a code. It is a separate choice, off by default, only on the host. The owner's words: "full, with a separate choice (only me, or I do not care; some wording that makes clear that this is just the full-access mode)".

Also accepted: full access is given only on the host; a phone can approve view access only (both modes; changes ADR 0016).

The spec, ADR 0021 and code tasks 0565-0576 follow from this.
