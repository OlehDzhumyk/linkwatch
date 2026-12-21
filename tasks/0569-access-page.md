---
id: 0569
title: Access page: let in, reject and revoke in the UI
status: todo
priority: p1
size: m
depends: 0568
branch:
---

## Why

The first visible half of task 0564: approvals in the UI on the host. The mockup is approved. Spec: §5, §8 item 8.

## Done when

- [ ] `#access` shows waiting devices, the code field, the match and the device list, as in the mockup. It is in the menu; a guest does not see it.
- [ ] "Let in" is off until the service gives a match. No waiting device has its own "Let in" button.
- [ ] "Full access" is a choice only on the host. A phone says who gives full access.
- [ ] "Revoke all" and "End old sign-ins" are only on the host. "Revoke all" asks once.
- [ ] The waiting page hides the QR behind a button. Texts in EN and UK. `dist` and the ts-rs types are committed.

## How to check

Rejects: with two waiting devices, the page lets one in before a code is typed.

UI rows for host, full and view. `npm run check`, full CI. The owner looks at the page on the host and on a phone.

Model: Sonnet.
