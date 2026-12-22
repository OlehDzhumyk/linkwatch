---
id: 0572
title: Home mode in the UI: offer, badge, new router
status: done
priority: p1
size: m
depends: 0576
branch: t3/task-0572
---

## Why

The mockup is approved. The choice "everyone" is not in the mockup (owner 2026-12-21). Spec: §3, §6, §8 item 8.

## Done when

- [x] The "Now" view on the host shows the offer. After "No" it does not come back for this network. A phone never shows it.
- [x] The confirmation shows the network that is saved. A Wi-Fi without a password has a reason and no button.
- [x] The badge is in the top bar and opens the card. `unknown` has no badge. The three ways out of the mode look as in the mockup.
- [x] "Turn off" is one press on each full-access browser. "Turn on" and the new router are only on the host.
- [x] On the host the card has the choice "Only devices that you let in" (default) or "Full access for everyone on the home network", with the hint of §8. It is not part of the set-up question, and "on" asks once.
- [x] While it is on, the badge of every page says "Home · open to all", the card has "Turn off" for each full-access browser, also without a key, and the access page has the text on revoked devices.
- [x] When access without a key stops, an open page tries again for 30 s before it shows the sign-in page: a short Wi-Fi fault on the host also stops it.
- [x] A browser without a key sees no list of keys or waiting devices.
- [x] While "everyone" is on, the page says before and after "Yes" that "home mode on" for the same or a new router turns it off (from 0576; the command says it already).
- [x] `docs/INSTALL.md` (review 0576 r2-n1): when the owner set `[router] upnp_url` to another host, a probe without a key can also go to that host. Now the text says "no other address".
- [x] The owner looks at the choice and the badge before the merge. (Accepted 2026-12-22, also the card without "since when"; told by the coordinator.)
- [x] Texts in EN and UK. `dist` is committed.

## Facts from 0576

- `GET /api/home`: `everyone` (true: the choice is on, at each state), `via` (`everyone`: this browser has no key), `details.saved.seen`.
- "Turn on": `POST /api/home` `{"everyone": true, "seen": <details.saved.seen>}`, host only; 409 when the saved home changed or home mode is off.
  "Turn off": `{"everyone": false}`. Access starts with the next 5 s pass.
- A browser with `via = everyone` gets 403 from `/pair`, `/api/pair*` and `/api/credentials*`: do not ask for them.
- The record has no day of the choice. "Since when" (§6) needs a new field in `web-home.toml`, or the text goes without it: ask the owner.
- `POST /api/credentials/revoke` answers `everyone_stays`; the access page shows its text already (`access_keys.ts`).

## How to check

Rejects: a full-access phone shows "Turn on" "Yes, my new router" or the way to turn "everyone" on; or "everyone" is on and a page does not show it.

UI rows: state × host, full, view, no key with "everyone". `npm run check`, full CI.

Model: Sonnet.

## Follow-ups

- From review 0572 r1 (F11): `POST /api/home` `{"decline": true}` has no `seen`. When the network changes between the picture and "No", the service declines the network of now. This gives no access. Send `seen` with `decline`, and answer 409 when it differs (a change of the API).
