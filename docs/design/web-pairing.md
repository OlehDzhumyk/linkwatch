# Web pairing: approve a new browser by code and QR; guest view access (task 0443)

Status: step 2 done (full access by code and QR; ADR 0016, with its changes to §3 and §7); step 3
done (guest view access, §8, §9; ADR 0017 has the role table by route group). Depends on 0440 (token file, `web token --qr`).
Builds on [web-token.md](web-token.md) and [access-model.md](access-model.md); this spec
replaces access-model.md §5 (one-time link) for 1.0 and changes §3 for view credentials (§9).
Next: [home-mode.md](home-mode.md) (task 0564, ADR 0021). It changed this spec: own keys (0566), full access only on
the host (0567), the first 4 characters and the rejection (0568). §2 to §7 say the state after 0568; for the rights, the key
file and its limits (§8, §9) home-mode.md §3 and §4 count. States: ADR 0016.
Contract: §2 to §7. Replaced: §9 (home-mode.md §4). History: §12 to §14.

## 1. Goal and owner rules

A second browser signs in without the token text. A guest gets view-only access.
Owner rules (2026-12-08): no project infrastructure (no relay, no name service, no cloud);
nobody types a token by hand (the token field is a fallback); plain HTTP on the LAN; pairing
before 1.0 (step 2); guest right after, own branch (step 3). No new `Verdict`, cause or
`Attribution` value: pairing is access, not network evidence.

## 2. Flow

1. A browser without a valid cookie gets the sign-in page. The page shows a **pairing code**
   (`k7mq-2xfp`), a QR and two ways to approve. The token field moves into a closed
   `<details>` block ("Sign in with the token").
2. The server keeps a **waiting entry** for this browser (§4) and sets the cookie
   `linkwatch_pair` (the wait secret). A reload with that cookie shows the same code.
3. The owner approves, in one of two ways:
   - **Scan**: a phone that is signed in as owner scans the QR. The QR opens
     `/pair?code=k7mq2xfp` on the phone. The **Allow page** shows the code, the user agent
     and the IP address of the waiting browser, and its age. The owner presses "Allow". A phone gives
     view-only access; full access needs a host request (home-mode.md §3).
   - **Device command**: `sudo linkwatch web approve k7mq-2xfp` (§6).
4. The waiting page polls `GET /signin/pair/status` every 2 s with a small script
   (`/signin.js`). On `approved` it opens `/signin/pair/done`. That route consumes the entry,
   sets the cookie (`linkwatch_token`, 90 days, as 0439) with a new key of this browser and answers 303 to the page the
   person wanted (`next`, kept in the entry at creation, through `safe_next`).
5. Without JavaScript: a "Continue" link to `/signin/pair/done` (it answers the page again with
   "not approved yet" while the entry waits).

Decisions:

- **Direction: the new browser shows, the owner approves.** Reason: the QR and the code are
  public; photographing them gives nothing (§5). Not chosen: access-model.md §5 "Add a device",
  where the owner's screen shows a QR that holds a secret for 10 minutes; whoever photographs it
  first gets in, and it needs a signed-in owner browser for every new device.
- **QR content**: `http://<Host>/pair?code=<8 chars, no hyphen>`. `<Host>` is the `Host`
  header of the waiting browser's request (already checked by `host_allowed`), so the URL names
  an address that worked on this network. When the host is `localhost`, `127.0.0.0/8` or
  `[::1]`, the page shows no QR (a phone cannot open it), only the code and the command.
  Rendered on the server as inline SVG with `qrcodegen` (already a dependency of the binary for
  `web token --qr`; it becomes a workspace dependency used by `lw-web` too). Not chosen: a QR
  drawn by a JS library (a new dependency in the UI, and the page must work without a build).
- **Poll, not long-poll**: one cheap GET per 2 s (`limits::PAIR_POLL_S = 2`, reason: the
  person waits at most 2 s after "Allow"; one GET per 2 s per waiting tab costs nothing).
  The script polls only while the tab is visible. Not chosen: long-poll or SSE (a held
  connection per tab, a timeout path, and the SSE semaphore of 16 is for the live view).
- **Script on the sign-in page**: `crates/lw-web/src/signin.js`, plain JavaScript, about 40
  lines, embedded like `signin.css`, public path. The sign-in CSP becomes
  `default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`.
  Not chosen: `<meta http-equiv="refresh">` (a reload every few seconds clears a token that
  a person types into the fallback field).

## 3. The secret

| Item | Value | Reason |
|---|---|---|
| Code | 8 characters, Crockford base32 lowercase (`0-9 a-h j k m n p-t v-z`), shown `xxxx-xxxx` | A person reads it from a screen and types it in a terminal; no `i l o u` |
| Code input | case-insensitive; `-`, spaces ignored; `o`→`0`, `i`/`l`→`1` | A misread letter still matches |
| Short code | the first 4 characters are enough for `web approve`, `match` and `approve`; `/pair` takes 8. No two entries of the table share them | Quick to type; the `/pair` page shows the full code, so 4 characters must not open it |
| Wait secret | cookie `linkwatch_pair`, 26 chars `a-z2-7` (130 bits, `getrandom`), `HttpOnly; SameSite=Strict; Path=/; Max-Age=300` | Only this browser can claim; a cross-site page cannot send it |
| Code life | 5 min from creation (`PAIR_CODE_LIFE_S = 300`) | Owner rule |
| Claim window | 60 s after approval, never after the code life plus 60 s (`PAIR_CLAIM_WINDOW_S = 60`) | The poll needs at most 2 s; a closed tab must not keep a live approval |
| Use | once: `/signin/pair/done` removes the entry before it sets the cookie | Owner rule |
| Waiting entries | at most 8 in total (`PAIR_MAX_WAITING`), at most 2 per source IP (`PAIR_MAX_PER_IP`) | Memory stays small; one device cannot fill the table |
| Over the limits | a third entry from one IP drops that IP's oldest; a 9th entry in total is refused: the page shows "too many waiting sign-ins, try again in a few minutes" and the token field | Refusing others (not dropping them) keeps an owner's open code alive |
| Approve | owner credential only (cookie or `Authorization: Bearer`), plus the CSRF rule of §7; full access only by a host request | |
| Reject | ends the entry; its address gets no new code for 10 min (`PAIR_BLOCK_S`), at most 64 addresses (`PAIR_BLOCKS_MAX`). Not blocked: loopback, and the host address that the client connects to | A refused browser does not ask again at once; a proxy on the host puts every client behind such an address |

The code is not a credential. Alone it cannot claim anything: the claim needs the wait secret
of the browser that made the code. So the code needs no rate limit against guessing; 40 bits
only keep a mistyped code from matching another waiting entry.

**Issued credential: an own key for each browser**, `full` or `view` (task 0566, home-mode.md §4). Step 2 gave
the main owner token; no cookie gets it now.

**Revocation**: `web revoke <name>` ends one browser, `web token --new` ends every one. An approval that waits for its claim stores a fingerprint of
the owner token (random key per process); a claim after a token change gets `gone`. An approval by a key
counts only while that key is in the list (home-mode.md §4).

## 4. State

- Memory only: a `Mutex<Pairing>` in `AppState`. A restart drops every waiting entry; the
  waiting page gets `gone` and shows "The device restarted. Get a new code." with a button that
  reloads `/signin`. Reason: a code lives 5 minutes and a restart is rare; a file would put
  wait secrets on disk and need cleanup. Not chosen: a file in the data directory.
- Entry: a random id, `code`, wait secret, created, source IP and own address of the connection, user agent
  (first 120 chars), `next`, state (`Waiting`, `Approved`, `Rejected`). Expired entries are removed
  on each access to the table (no timer task).
- The table is pure: `new_entry`, `by_code`, `approve`, `reject`, `status`, `claim` of `Pairing`. Clock and random bytes
  come from the caller, so tests need no sleep.
- No code, no part of a code, no wait secret and no token is logged, at any level: 4 characters are enough to
  approve. One `info` line per approval (how, kind) and one per rejection.
- Known cost (release security review 2026-12-10, should 2): the table holds at most 8 waiting
  entries (`PAIR_MAX_WAITING`) and 2 per source IP (`PAIR_MAX_PER_IP`). A LAN peer with 4
  addresses that loads the sign-in page twice per 5 minutes keeps the table full. The owner's
  new device then gets the `too_many` alert and no code; it signs in with the token field or
  `sudo linkwatch web token --qr`. Pairing is denied, no access is given. Not chosen: a reserved
  place or dropping the oldest entry of the busiest IP; both add rules for a rare attack.

## 5. What a person on the same Wi-Fi can and cannot do

| A person who... | can | cannot |
|---|---|---|
| sees or photographs the code or QR | open the Allow page (only as owner) | claim the cookie (needs the wait secret of that browser) |
| opens many sign-in pages | hold 2 entries per IP; with 8 IPs, block new codes for 5 min | stop the token field or `web token --qr` |
| sends their own QR to the owner ("scan this") | get in if the owner presses Allow | – (the Allow page says: "Allow only a browser that you see in front of you", and shows its IP and user agent) |
| captures traffic (no client isolation, ARP spoofing) | read the wait cookie and later the token cookie | more than web-token.md §6 already states: plain HTTP is the known cost |
| is a guest (step 3) | read what the UI shows | approve, revoke, control (§8) |

## 6. Device command `linkwatch web approve`

- `sudo linkwatch web approve <code>`: approves full access; the first 4 characters are enough. `--view` and
  `--name <name>` give view-only access.
- `sudo linkwatch web approve` without a code: lists waiting entries (code, age, IP, user
  agent). Exit 0, also when the list is empty.
- **How it reaches the service: HTTP to its own listener** with `Authorization: Bearer <owner
  token>`, `POST /api/pair/approve`, JSON `{"code": "...", "kind": "full"}`. The command reads
  the token as `web token` does (config token, else the token file; needs sudo), and asks
  `web_access::probe_addr(listen)` (0440: `0.0.0.0` becomes `127.0.0.1`), with the 1 s
  `ANSWER_TIMEOUT`. The request is HTTP/1.0 over `std::net::TcpStream`, written by hand as
  `web_access::ui_answers` does (no new crate). The token never leaves the host (loopback, or
  the host's own address).
  Reason: the waiting entries are in the service's memory; the HTTP API already has the auth,
  the CSRF rule and a client pattern. The command sends the token only to a socket of the service (task 0575), from
  a loopback address of its own (task 0596). Not chosen: a Unix control socket (none exists:
  `lw-run/src/control.rs` is an in-process channel plus `control.json` read at start; a socket is
  a new listener with its own permissions and protocol); a drop file in `/run` (the service
  must scan a directory, and root writes into a directory the service user owns).
- Answers: 200 → `Approved k7mq-2xfp (Firefox on Android, 192.0.2.30): full access. The browser
  opens the UI within 2 s.` exit 0. 404 → `No waiting sign-in with code k7mq-2xfp. Codes live 5
  minutes: reload the sign-in page for a new code.` exit 1. 409 → `Code k7mq-2xfp is already
  approved.` exit 1. Nothing listens → `The linkwatch service does not answer on 127.0.0.1:8080. ...`
  exit 1: the text names the possible causes (the service is stopped; it could not take its port), the
  step for each and the journal line with the real cause. It is one text for all `web` commands
  (`src/cli/web_down.rs`, tasks 0830, 0849). The service closes the connection after the request with the
  token → the text says that a change can be done already (task 0849). No token (open UI) or bad token file → the 0440
  messages, exit 1, no request sent. Port held by another program → 0440 "port busy" text.

## 7. Routes (step 2)

| Route | Who | What |
|---|---|---|
| `GET /signin`, 401 sign-in page | anyone | page with code, QR, token fallback; makes or reuses the entry |
| `GET /signin.js` | anyone (public path) | poll script |
| `GET /signin/pair/status` | holder of `linkwatch_pair` | `{"state":"waiting"\|"approved"\|"rejected"\|"expired"\|"gone","left_s":n}`, `no-store` |
| `GET /signin/pair/done` | holder of `linkwatch_pair` | approved: consume, cookie with a new key, clear pair cookie, 303 to `next`; else the page with the state |
| `GET /pair?code=` | anyone (public path) | owner: Allow page; others: "Open this on a browser that is signed in as the owner, or run `sudo linkwatch web approve <code>`" (no IP, no user agent) |
| `POST /pair` (form: `code`, `kind`) | owner | approve; then "Allowed. The other browser opens the UI within 2 s." |
| `GET /api/pair` | owner | waiting list. The command (Bearer from the host) gets the codes; every other owner gets id, label, address, path and age |
| `POST /api/pair/match` | owner | `{"code"}`: the waiting browser of this code, without the code |
| `POST /api/pair/approve` | owner | `{"code","kind","name"?,"id"?}`; only the command gets the code in the answer |
| `POST /api/pair/reject` | owner | `{"id"}`: ends the entry and blocks its address. The answer `blocked` is false for an address of the host: it is not blocked |

- `/pair`, `/signin.js`, `/signin/pair/*` join `public_path`. The guard still computes
  `Authed` for them (today it inserts `Authed(false)` for public paths without a check); the
  handler decides.
- CSRF: `POST /pair` requires an `Origin` header that `same_origin` accepts: equal to `Host`, or
  `null` with `Sec-Fetch-Site: same-origin`. Pages send `Referrer-Policy: same-origin` (task
  0475), so a browser posts the real `Origin`, also on plain HTTP, where it sends no
  `Sec-Fetch-*`; no `Referer` goes to another origin. This is
  stricter than `same_origin`, which allows a missing `Origin`; every browser sends `Origin` on a
  form POST. `POST
  /api/pair/approve` uses `require_post_auth` (same origin + JSON). The Allow page answers with
  `frame-ancestors 'none'` (no clickjacking of "Allow").
- `Access::Open` (no token): no code on the page (it redirects to `/` as today); approve → 403
  `NO_TOKEN`. `Access::Locked`: the page shows no code; approve → 403 `BAD_TOKEN_FILE`.
- Body limit: `CONTROL_BODY_LIMIT` on both POST routes.

## 8. Guest view-only access (step 3)

- **Approve as view**: the Allow page gets two radio buttons, "View only" (checked, owner
  decision access-model.md §11 Q1) and "Full access" (only for a host request, task 0567), and a name field (default
  `guest-<first 4 chars of the code>`, rule `[a-z0-9-]{1,32}`). CLI: `--view [--name n]`.
- **Claim**: the service makes a new view credential, stores its hash (§9), and sets
  `linkwatch_token=<new guest secret>` (26 chars `a-z2-7`). The cookie format stays (access-model.md §4).
- **Guard**: the match gives a role: `Owner`, `View` or none. `Authed(bool)` becomes
  `Role` in the request extensions. Rule for `View`:
  - GET and HEAD: allowed, except owner-only routes: `/api/pair*`, `/api/credentials*`. `/pair` shows the "not owner" page.
  - Any other method: 403 `view-only access: ask the owner for full access`, before the handler.
    This covers `POST /api/control/session`, `/api/router/probe`, `/api/router/cve`, and every
    later POST route without a list to keep.
- `control_off` gives `view-only access` for `View`. `ControlResponse` gets
  `access: "owner" | "view" | "open"` (ts-rs binding regenerated). The UI already hides
  control by `enabled`; it adds a pill "View only" / "Тільки перегляд (гість)" in the measure card
  (`measure.ts`, keys `map.view_only` in `locale_en.ts` and `locale_uk.ts`).
- Owner-only API: `GET /api/credentials` (names, kind, created), `POST /api/credentials/revoke`
  `{"name": "..."}` or `{"all": true}`. CLI: `sudo linkwatch web revoke <name>`, `--all`,
  and `sudo linkwatch web guests` (list). Same HTTP way as §6. A UI list is after 1.0.
- A guest cannot approve another browser (owner only), so a guest cannot widen access.

## 9. Where view credentials are stored (step 3)

The service runs as `linkwatch` and cannot write `/etc/linkwatch/web-credentials.toml` (0640
`root:linkwatch`). So view credentials go to **`<data_dir>/web-guests.toml`**, mode 0600,
owner `linkwatch`, written by the service only (atomic, `lw_config::guests::write`):

```toml
# linkwatch guest (view-only) credentials. Revoke: sudo linkwatch web revoke <name>
version = 1
owner = "<first 16 hex of SHA-256 of the owner token>"

[[credential]]
name = "guest-k7mq"
kind = "view"
secret_sha256 = "<64 hex>"
created = "2026-12-20T18:00:00Z"
made_by = "scan"            # or "command"
```

- Reader rules: `version = 1` only; `kind` must be `view` (anything else = bad file, so a
  service bug or an edit can never make an owner); unknown keys = bad file; at most 20
  credentials (`MAX_GUESTS`, reason: a home has few devices; a 21st approve → 409); names
  unique.
- **Rotation ends all**: when `owner` does not match the current owner token, every entry is
  ignored, and the next write empties the list. So `web token --new` (or a new `[web] token`)
  ends every guest, also when the service was stopped. The service reads the file again when
  its stamp changes, as the token file (2 s).
- Bad file: guests get no access, the owner keeps access, one warning per change; `check`
  prints `WARN web guests` with `fix: sudo linkwatch web revoke --all`.
- Not in the support pack, not in a session folder. SHA-256: crate `sha2` (in `Cargo.lock`
  through other crates; check licence before it becomes direct).
- Not chosen: access-model.md §3 v2 (one file for all kinds): it needs the service to write a
  root-owned file that holds the owner secret, or root to write for each guest. Owner question 2.

## 10. The first device

The first device signs in with the terminal QR of 0440 round 2b: `sudo linkwatch web token --qr`
shows a QR of `http://<address>:8080/?token=<owner token>`. From then on it approves other
browsers by scan. With no signed-in device, `sudo linkwatch web approve <code>` works in the same
terminal. The sign-in page names both: "Scan this code with a phone that is signed in, or run
on the device: `sudo linkwatch web approve k7mq-2xfp`. First device: `sudo linkwatch web token --qr`."

## 11. Texts (sign-in and Allow pages, `signin.rs` / `pairing_pages.rs`)

| Key | English | Українською |
|---|---|---|
| approve_title | Approve this browser | Підтвердьте цей браузер |
| approve_scan | Scan the code with a phone that is signed in to linkwatch. | Відскануйте код телефоном, на якому вже виконано вхід у linkwatch. |
| approve_type | Open linkwatch on the measuring computer. In its menu ⋯ choose Access, then type this code: | Відкрийте linkwatch на вимірювальному комп'ютері. У меню ⋯ виберіть «Доступ» і введіть цей код: |
| show_qr | Show the QR code | Показати QR-код |
| approve_cmd | Or run on the measuring computer: | Або виконайте на вимірювальному комп'ютері: |
| waiting | Waiting for approval… The code works for {min} more minutes. | Чекаємо на підтвердження… Код діє ще {min} хв. |
| rejected | The owner refused this browser. | Власник відхилив запит цього браузера. |
| expired | The code expired. | Код більше не діє. |
| gone | The device restarted or the code was used. | Пристрій перезапустився, або код уже використано. |
| new_code | Get a new code | Отримати новий код |
| allow_q | Allow this browser to open linkwatch? | Дозволити цьому браузеру відкрити linkwatch? |
| allow_warn | Allow only a browser that you see in front of you. | Дозволяйте лише браузер, який ви бачите перед собою. |
| allow | Allow | Дозволити |
| allowed | Allowed. The other browser opens the UI within 2 s. | Дозволено. Інший браузер відкриє інтерфейс за 2 с. |
| not_owner | Open this page on a browser that is signed in as the owner. | Відкрийте цю сторінку в браузері, де виконано вхід власника. |
| token_fallback | Sign in with the token | Увійти з токеном |

Step 3 adds: `view_only` "View only" / "Тільки перегляд", `full` "Full access" / "Повний доступ",
`name` "Name of this device" / "Назва цього пристрою".

## 12. Tests (one row per case; "wrong build" = the defect the row catches)

Pure table tests in `crates/lw-web/src/pairing_tests.rs` (fake clock, fixed random bytes);
route tests in `signin_tests.rs` / `pairing_tests.rs` through the router (`test_util`).

| # | Case | Expect | Wrong build it catches |
|---|---|---|---|
| 1 | Claim twice with the same pair cookie | 1st: 303 + token cookie; 2nd: `gone`, no `Set-Cookie` | entry not removed on claim (code reused) |
| 2 | Approve at creation + 301 s | 404, entry gone | life not checked on approve |
| 3 | Claim at approval + 61 s | `expired`, no cookie | claim window not checked |
| 4 | Claim with the code but another browser's pair cookie, or none | no cookie | claim by code instead of by wait secret |
| 5 | `POST /pair` and `POST /api/pair/approve` without a cookie, with a wrong cookie | 401/403; entry still `Waiting`; then an owner approve works | unsigned browser approves |
| 6 | Owner cookie + `Origin: http://evil.example`; `Sec-Fetch-Site: cross-site`; form POST without `Origin` | 403 each; entry `Waiting` | cross-site approve |
| 7 | Bearer without `Origin` (the command) | 200 | CSRF rule that blocks the CLI |
| 8 | 3rd entry from one IP; 9th entry in total; reload with a valid pair cookie | 1st of that IP dropped; 9th refused with the text; same code | table can be filled by one device; reload makes new codes |
| 9 | Code input `K7MQ-2XFP`, `k7mq2xfp`, ` k7mq 2xfp `, `o`/`i`/`l` swaps; 7 chars | all match; 7 chars → 400 | strict compare of a typed code |
| 10 | New `AppState` (restart) with the old pair cookie | `gone` | state survives where the spec says memory only |
| 11 | Approve, then the token file changes, then claim | `gone`, no cookie | old approval claims after rotation |
| 12 | `Access::Open`, `Access::Locked` | no code on the page; approve 403 with `NO_TOKEN` / `BAD_TOKEN_FILE` | pairing gives a cookie with no token to give |
| 13 | User agent `<script>x</script>` on the Allow page | escaped; IP and code shown | HTML injection on the owner's page |
| 14 | QR target for Host `192.0.2.10:8080`, `localhost:8080`, `[::1]:8080` | `http://192.0.2.10:8080/pair?code=k7mq2xfp`; none; none | QR to an address a phone cannot open |
| 15 | Token cookie value from `done` | equals the owner token; `HttpOnly`; status JSON never holds it | token in a JS-readable answer |
| 16 | CLI (`src/cli/web_approve.rs`, a test `TcpListener` answers) 200 / 404 / 409 / no listener / no token | texts of §6, exit codes; request has `Bearer` and JSON, no `Origin`; no token → no connection | CLI that approves with no running service, or leaks the token |

Step 3 rows (`guest_tests.rs`, `lw-config` `guests` tests):

| # | Case | Expect | Wrong build it catches |
|---|---|---|---|
| G1 | Guest: GET `/api/status`, `/api/report` | 200 | guest gets nothing |
| G2 | Guest: POST `/api/control/session`, `/api/router/probe`, `/pair`, `/api/pair/approve`, `/api/credentials/revoke` | 403 view-only; no switch sent (test control channel stays empty) | guest POST to a control route |
| G3 | Guest: GET `/api/pair`, `/api/credentials` | 403 | owner-only reads open to guests |
| G4 | Guest: `GET /api/control` | `enabled: false`, `access: "view"` | UI shows control to a guest |
| G5 | Revoke `guest-k7mq`, next request with its cookie | sign-in page "no longer works" | revoke not applied |
| G6 | `web token --new` (owner changes), guest request after recheck | sign-in page | rotation keeps guests |
| G7 | Guests file with `kind = "owner"`, unknown key, `version = 2` | bad file; guests 401, owner 200; `check` WARN | file that widens access |
| G8 | Guests file text after approve | holds `secret_sha256`, never the cookie value | plain secret on disk |
| G9 | 21st guest; duplicate name | 409 | no limit |
| G10 | Support pack of a data dir with `web-guests.toml` | the file is absent | guest hashes in a shared pack |

## 13. Files and rounds

Step 2 starts after 0440 round 2b is merged (same files). One worker (Sonnet), full CI.

- `crates/lw-web/src/pairing.rs` (new: pure table, code format), `pairing_pages.rs` (new: code
  block, QR SVG, Allow page), `pairing_tests.rs` (new), `signin.js` (new), `signin.rs`,
  `signin.css`, `signin_tests.rs`, `access.rs`, `lib.rs` (state, routes), `limits.rs`,
  `api/mod.rs`, `api/auth.rs`, `crates/lw-web/Cargo.toml`.
- `Cargo.toml` (workspace deps `qrcodegen`, `getrandom` for `lw-web`), `Cargo.lock`.
- `src/main.rs` (`web approve`), `src/cli/mod.rs`, `src/cli/web_approve.rs` (new).
- `docs/INSTALL.md` (section "Sign in another browser"), `CHANGELOG.md` (Unreleased),
  `docs/adr/0016-pairing-by-code-the-new-browser-shows-the-owner-approves.md`,
  `docs/design/web-pairing.md` (status line), `tasks/done/0443-web-pairing.md`.

Step 3 (own branch, after step 2 merges). One worker (Sonnet), full CI and UI build.

- `crates/lw-config/src/guests.rs` (new: format, parse, write), its tests, `lib.rs`.
- `crates/lw-web/src/guests.rs` (new: holder with recheck), `guest_tests.rs` (new),
  `access.rs` (`Role`), `pairing.rs`, `pairing_pages.rs`, `api/auth.rs`, `api/control.rs`,
  `api/credentials.rs` (new), `api/mod.rs`, `Cargo.toml` (`sha2`).
- `src/main.rs`, `src/cli/web_approve.rs` (`--view`, `--name`), `src/cli/web_guests.rs` (new:
  `revoke`, `guests`).
- `crates/lw-check` (guests file line), `crates/lw-support-report` (test G10 only).
- `src/web/ui/src/measure.ts`, `locale_en.ts`, `locale_uk.ts`, `api/ControlResponse.ts`, `dist/`.
- `docs/design/access-model.md` (§3 points to §9 here), `docs/INSTALL.md`, `CHANGELOG.md`,
  `docs/adr/0017-guest-credentials-in-a-service-written-file.md`, `tasks/done/0443-web-pairing.md`.

Hit every surface: CLI yes (`web approve`, step 3 `web revoke`, `web guests`); web API yes;
live monitor no; verdicts no (no new value); strings yes (sign-in and Allow pages EN/UK in Rust,
step 3 UI keys in both locales); API types: step 3 only (`ControlResponse.access`); features:
`--no-default-features` passes (no feature gate); `check`: step 3 only; docs: INSTALL,
CHANGELOG, ADR per step. How to check: full CI on the CI host; manual on a LAN with two
phones: scan path, command path, expiry, restart, (step 3) guest cannot switch the session.

## 14. Owner questions

Owner 2026-12-08: yes to 1, 2 and 3 (90 days). Step 2 ADR number: 0016; step 3 ADR: 0017.

1. Full approval gives the browser the main owner token, so one full browser cannot be revoked
   alone before 1.0 (only `web token --new`, which ends all). Recommended: yes. Reason: no
   credential format change for owners before 1.0; guests (the common extra device) can be
   revoked alone in step 3.
2. Guest credentials in `<data_dir>/web-guests.toml`, written by the service, kind `view` only,
   in place of access-model.md §3 v2 (one root-owned file). Recommended: yes. Reason: the service
   never writes the file with the owner secret, and the guest reader cannot make an owner.
3. Guest lifetime: no end date on the credential, the cookie lives 90 days as the owner's,
   revoke by name. Recommended: yes. Reason: one cookie rule; a technician visit ends with
   `web revoke`. Alternative: a guest expires after 7 days by default.
