---
id: 0572
title: Home mode in the UI: offer, badge, new router
status: todo
priority: p1
size: m
depends: 0576
branch:
---

## Why

The mockup is approved. The choice "everyone" is not in the mockup (owner 2026-12-21). Spec: §3, §6, §8 item 8.

## Done when

- [ ] The "Now" view on the host shows the offer. After "No" it does not come back for this network. A phone never shows it.
- [ ] The confirmation shows the network that is saved. A Wi-Fi without a password has a reason and no button.
- [ ] The badge is in the top bar and opens the card. `unknown` has no badge. The three ways out of the mode look as in the mockup.
- [ ] "Turn off" is one press on each full-access browser. "Turn on" and the new router are only on the host.
- [ ] On the host the card has the choice "Only devices that you let in" (default) or "Full access for everyone on this network", with the hint of §8. It is not part of the set-up question, and "on" asks once.
- [ ] While it is on, the badge of every page says "Home · open to all", the card has "Turn off" for each full-access browser, also without a key, and the access page has the text on revoked devices.
- [ ] When access without a key stops, an open page tries again for 30 s before it shows the sign-in page: a short Wi-Fi fault on the host also stops it.
- [ ] A browser without a key sees no list of keys or waiting devices.
- [ ] The owner looks at the choice and the badge before the merge.
- [ ] Texts in EN and UK. `dist` is committed.

## How to check

Rejects: a full-access phone shows "Turn on" "Yes, my new router" or the way to turn "everyone" on; or "everyone" is on and a page does not show it.

UI rows: state × host, full, view, no key with "everyone". `npm run check`, full CI.

Model: Sonnet.
