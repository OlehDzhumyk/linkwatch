---
id: 0572
title: Home mode in the UI: offer, badge, new router
status: todo
priority: p1
size: m
depends: 0569, 0571
branch:
---

## Why

The mockup is approved. Spec: §6, §8 item 8.

## Done when

- [ ] The "Now" view on the host shows the offer. After "No" it does not come back for this network. A phone never shows it.
- [ ] The confirmation shows the network that is saved. A Wi-Fi without a password has a reason and no button.
- [ ] The badge is in the top bar and opens the card. `unknown` has no badge. The three ways out of the mode look as in the mockup.
- [ ] "Turn off" is one press on each full-access browser. "Turn on" and the new router are only on the host.
- [ ] Texts in EN and UK. `dist` is committed.

## How to check

Rejects: a full-access phone shows "Turn on" or "Yes, my new router".

UI rows: state × host, full, view. `npm run check`, full CI.

Model: Sonnet.
