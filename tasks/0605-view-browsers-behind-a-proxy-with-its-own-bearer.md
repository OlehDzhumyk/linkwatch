---
id: 0605
title: "A `view` browser and the sign-in form behind a proxy with its own Bearer do not wait for it"
status: todo
priority: p3
size: s
depends: 0603, 0570
branch:
---

## Why

Review 0603 r1 (`reviews/2026-12-22-0603-claude-opus-5-6-r1.md`), findings F1 to F5, by reading. The guard remembers only the last wrong value, so the Bearer X of a proxy counts again after each other value:
- X, then five typed wrong tokens in the form with X between them, reach the limit of 10. Then all `view` browsers and all browsers without a key behind the proxy get 429, and the right token in the form too.
- A proxy that adds a different Bearer for each user locks two `view` browsers after 10 requests.

The base had the same or a worse result. CHANGELOG and LIMITS say "one wrong token" and "10 wrong tokens": not exact.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): INSTALL.md 431-433 now describes the revoke. The fault is still in the code: `token_guard.rs` gives the owner role for a view key with the right token.

## Done when

- [ ] In the wait, a `view` key with any token beside it gets the `view` rights; the answer is the same for a right and a wrong token.
- [ ] `POST /signin` does not count a Bearer or `?token=`: it does not compare them there.
- [ ] CHANGELOG and `docs/LIMITS.md` state the exact limit that stays.
- [ ] The table in `crates/lw-web/src/token_guard.rs` also has: an old cookie after its end date, `view = "open"`, a locked server, a full list (F2, F3).
- [ ] `docs/design/home-mode.md` line 32 says "without the cookie of a `full` key"; `docs/INSTALL.md` lines 431 to 433 do not promise that a `view` browser goes on (F4).
- [ ] CHANGELOG says that a POST with a `full` cookie and the right Bearer needs `Origin`; one test row without `Origin` (F5).

## How to check

Rejects: the wait gives a different answer for a right and a wrong token beside a `view` key, or a client without a key tries more than 10 tokens in one minute.

Model: Opus (web auth).
