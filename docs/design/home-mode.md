# Home mode and the UI on the host (task 0564)

Status: spec, waits for the owner's yes. The mockup and decisions 1A 2A 3A 4A are approved
(2026-12-21, [task 0564](../../tasks/0564-home-network-mode-and-host-ui.md)). ADR:
[0021](../adr/0021-own-key-for-each-browser-full-access-only-on-the-host.md). Builds on
[web-pairing.md](web-pairing.md) and [target-network.md](target-network.md). Code facts: master `83ecec78`.
All addresses, MACs and names below are placeholders.

## 1. Result in short

**"Home" removes repeated questions. It never gives access.** Access always needs a key.

1. Each browser gets its own key: `host`, `full` or `view`. Each key can be revoked alone.
2. The browser on the measuring computer signs in with a one-time link from `sudo linkwatch web open`.
3. Only the host gives full access. A phone with full access can approve view access only.
4. The approver types the first 4 characters of the code. The page never receives the codes.
5. A person on the host confirms a network as home. At home a sign-in renews itself, and a new
   measurement starts after 5 s with "Cancel" in place of a dialog.
6. No new `Verdict`, cause or `Attribution`. No golden file changes.

## 2. Terms

- **host**: the measuring computer. **host peer**: a TCP client whose address is loopback, or is
  equal to the local address of the connection. Both exist only on the host itself.
- **key**: a secret of one browser (cookie `linkwatch_token`, 26 characters, 130 random bits).
  The service stores only its SHA-256.
- **owner token**: the secret of `web-credentials.toml` or `[web] token`. Only root can show it.
- **host request**: a host peer with a `host` key, or a host peer with `Authorization: Bearer <owner token>`
  (the commands). A loopback address alone is never a host request.

## 3. Rights

`Role` stays `Owner`, `View`, `Anonymous` (ADR 0017), so guest masking does not change. `host`,
`full` and Bearer give `Owner`. A second request extension, `Caller { host: bool, key: Option<hash> }`,
holds the host request and the key.

| Action | Host request | `full` key, old cookie (§4), or Bearer from another address | `view` key |
|---|---|---|---|
| Read the UI; control the measurement | yes; yes | yes; yes | yes, masked; no |
| Approve `full` | yes | 403 | 403 |
| Approve `view` | yes | yes; not while "away" (§6, question 1) | 403 |
| Reject a waiting device | yes | yes | 403 |
| Revoke a key | any | `view` keys and its own | 403 |
| Revoke all keys but `host`; end old sign-ins (§4) | yes | 403 | 403 |
| Home mode on; confirm a new router; decline the offer | yes | 403 | 403 |
| Home mode off | yes | yes | 403 |

- No key (`Anonymous`): every row is refused, also with `[web] view = "open"`. That setting lets a GET
  without a key through the guard, so each new GET handler (`/api/home`, `/api/pair`, `/api/credentials`)
  refuses `Anonymous` itself with 401, as `credentials_list` does today.
- The revoke rows hold in the service: `POST /api/credentials/revoke` answers 403 with the reason, and
  removes nothing. Its body is one of `{"name": "..."}`, `{"all": true}` and `{"old_sign_ins": true}`.
- A `host` key counts only from a host peer. A copy is useless on another device, except through a proxy
  on the host (§7).
- A POST with a cookie must have an `Origin` equal to `Host`. Only Bearer may omit it. Today
  `same_origin` lets a missing `Origin` pass; this is stricter.
- `Access::Open` and `Access::Locked`: no pairing, no home mode, no `web open` (as pairing today).

## 4. Keys

**File.** `<data_dir>/web-guests.toml` becomes `version = 2` (same path, 0600, atomic, service only).

```toml
version = 2
owner = "<first 16 hex of SHA-256 of the owner token>"
old_cookie_until = "2027-03-21T10:00:00Z"   # §4 "Old cookies"; absent until the clock is synced
old_cookies_ended = false        # true after "End old sign-ins" or "revoke all"

[[credential]]
name = "phone-k7mq"
kind = "full"                    # host | full | view
secret_sha256 = "<64 hex>"
created = "2026-12-21T10:00:00Z"
expires = "2027-03-21T10:00:00Z"
last_used = "2026-12-21"         # one write per day at most
made_by = "access"               # access | scan | command | token | old_cookie | open
label = "Chrome, Android"        # from a fixed list, never the raw user agent
approved_by = "laptop"           # only when a `full` key approved it
```

- The reader takes versions 1 and 2. Any unknown key, kind or version makes the file bad: no key
  works, the owner token still works. Version 1 entries become `view`, with `expires` = import + 90 days.
- A downgrade finds version 2 and calls the file bad. No old version can read `full` as `view` or the reverse.
- A new owner token still ends every key (ADR 0017 `owner` rule), `host` too.
- Revoke of a `full` key also removes the entries with its name in `approved_by`. Entries that the
  host approved have no `approved_by` and stay. An approval with Bearer from another address has none too:
  its sender holds the owner token, and `web token --new` is the answer to that.
- An open live stream of a revoked key, of any kind, ends within 1 s (`guests::revoked` does this
  for guests today).
- While the host clock is not known as synced (`HostSample.clock_synced`), no key expires, is renewed
  or is removed for its age: a host without a clock battery can start in a wrong year. Limit: on a host
  that never reports a synced clock, a key ends only by a revoke.

**Ways to a key.** Every way below sets a new key, never the owner token, in the cookie.

| Way | Kind |
|---|---|
| Link of `web open`, opened by a host peer | `host` |
| Approval on the host page, or `web approve` | `full` or `view` |
| Approval on a phone, by 4 characters or QR | `view` |
| The owner token in the form, in `?token=` or in the QR of `web token --qr` | `full` (root showed it on the host) |

**Old cookies** (browsers that hold the owner token today):

| Case | Answer |
|---|---|
| `GET /` or `GET /pair` with an old cookie, before `old_cookie_until` | a new `full` key (`made_by = "old_cookie"`) replaces the cookie; no question |
| Approval of a device with an old cookie (a page from before the update) | 403 "load the page again": an approval needs a key for `approved_by` |
| Other GET or POST with an old cookie, before the date | the rights of a `full` key (§3), no new key (one page load sends many requests) |
| Old cookie after the date | sign-in page "no longer works" |
| "End old sign-ins", or "revoke all" | `old_cookies_ended = true`; this holds with a wrong clock too |
| Key list full | the old cookie works on; the access page says that the list is full |

`GET /pair` is in the first row because a phone can scan a QR before it opens `/`. Without its own key,
the view key that it approves would stay after the revoke of the phone.

`old_cookie_until` = the first time that this version runs with a synced clock + 90 days. Until then the
field is absent and old cookies count. The date is written once. Every old cookie ends by then
in its browser anyway (`COOKIE_MAX_AGE_S`). Limit: a copied old cookie can get a new key until that date. The page
says so next to "End old sign-ins"; `web token --new` is the answer to a captured token.

## 5. The host

**`sudo linkwatch web open`**

1. The command reads the owner token and probes the port, as `web approve` does (`web_approve::reach`).
2. It sends `POST /api/host/link` (host request, Bearer). The service keeps one link in memory: 130
   random bits, 60 s, one use. A new link replaces the old one.
3. It prints `http://127.0.0.1:8080/open?code=<code>`, the life, and for a host without a screen:
   `sudo linkwatch web approve <code of the new device>`. With `listen` on one address, it prints that address.
4. `GET /open` from a host peer removes the link, sets a `host` key and answers 303 to `/#access`.
   A used code from a browser with a valid `host` key also goes to `/#access` (a browser can load a
   link twice). From another peer: 403, and the link stays.

- The command starts no browser: the address would be in the process list, which other users can read.
- **`127.0.0.1`, not `localhost`** (question 3). A browser can try `[::1]` first for `localhost`. The
  service listens on IPv4 only (ADR 0014), so another local user can hold `[::1]:8080` and
  receive the code or the key. The cookie belongs to the name in the link. The sign-in page at
  `localhost` therefore links to the `127.0.0.1` address. No redirect: a proxy can send `Host: localhost`.
- The sign-in page shows the `web open` block first when the peer is a host peer and `Host` is a loopback name.

**Access page** (`#access`; button in the menu; hidden for `view`)

1. The service gives waiting devices without codes: random id, label, address, network name of the path, age.
2. The person types 4 characters. `POST /api/pair/match {code}` gives the one matching device or 404.
   The page shows it, and only then enables "Let in". No request has a "Let in" button of its own.
3. `POST /api/pair/approve {code, kind}` accepts 4 or 8 characters. Live codes differ in their
   first 4 characters: `new_entry` draws again on a match.
4. `POST /api/pair/reject {id}` ends the request (state `rejected` for the waiting page) and blocks
   that address for 10 min. A blocked address keeps the token form. A loopback address is never
   blocked: a proxy puts every client behind it.
5. `GET /api/pair` gives codes only to a Bearer host request (`web approve` without a code).
6. The device list has label, kind, last use and "Revoke". The host also gets "Revoke all" with one question.

**QR** (item 9): stays, for view access. The waiting page shows it after a button. `/pair` loses
"Full access" for every caller that is not a host request. The scan proves that the approver sees the screen.

## 6. Home mode

**Record** `<data_dir>/web-home.toml` (0600, atomic, service only): `version = 1`, `enabled`,
`gateway_mac`, `ssids` (at most 4), `confirmed` (date), `declined` (SHA-256 of SSID and MAC, at most 16).
One home for one host. A bad file means "off", one warning, a `check` WARN.

**Rule for one path.** Pure function in `lw-core`, `home_network.rs`. `same_target` stays as it is: it
accepts gateway IP and subnet when a MAC is unknown, and that is too weak here.

| # | Path now | State |
|---|---|---|
| H1 | no record, or `enabled = false` | `off` |
| H2 | gateway MAC unknown, or the last read is older than 15 s | `unknown` |
| H3 | cable, MAC equal | `home` |
| H4 | Wi-Fi, MAC equal, SSID in `ssids`, network not known as one without a safe password | `home` |
| H5 | Wi-Fi, MAC equal, other or unknown SSID (a guest Wi-Fi of the same router) | `away` |
| H6 | Wi-Fi, SSID in `ssids`, other MAC | `router_changed` |
| H7 | Wi-Fi, SSID in `ssids`, MAC equal, network known as `Open`, `OWE` or `WEP` | `away` |
| H8 | all else | `away` |

**H4 and H7 depend on the scan.** The security is that of the joined BSSID in `last_scan`; no entry for that
BSSID = not known. The first scan is 30 s after the start, the next ones each `scan_s` (1800 s by
default), and there is none with `scan_s = 0`. "Not known" stays `home` in H4: else each start and each
move to another access point would end home mode for up to 30 min. So a copy without a password can count
as home until the next scan, or always with `scan_s = 0`. It gains nothing but the rows of "What `home`
changes", for a key that already exists. To set up is stricter: "not known" is refused.

`unknown` gives no home rights and no badge. A router restart gives it for a short time.

**Rule for one request.**

1. Host request (`host` key, or Bearer as in `web home`): the best state of all paths (`home`, then `router_changed`, `away`, `unknown`).
2. Else, if the peer is a host peer (loopback, or peer address = local address): as rule 4. This is a proxy
   on the host, also one that forwards to the LAN address of the host; its clients can be anywhere.
3. Else the path that owns the local address of the connection, if the peer is in the IPv4 subnet of
   that path. `serve_conn` has the socket, so it adds `local_addr` beside `ConnectInfo`.
4. Else (VPN, container bridge, IPv6): `away`; with home mode off: `off`.

Limit: Linux can accept a packet for the cable address on the Wi-Fi interface. If a guest Wi-Fi has the
same subnet, its client can then count as home. It gains a renewal of its own key, no access.
The same holds for clients of a proxy on another LAN device: the service sees only the address of the proxy.

**Observation.** `security_loop` reads the gateway MAC, subnet and SSID of each path every 5 s. It also
writes them, with the own address and the read time, to a new `Live` field with `#[serde(skip)]`.

**What `home` changes.** Nothing else.

| | Mode `off` | `home` | `away`, `router_changed`, `unknown` |
|---|---|---|---|
| Key life | 90 days from creation, fixed | each use moves the end to now + 90 days | the end stays |
| New measurement | dialog | 5 s with "Cancel" | dialog |
| View approval on a phone | yes | yes | no, host only |
| Host page | offer to set up | card "on" | card "not home", or "is this your new router?" |

**Set up.** The host page shows the networks that the service sees now. The confirmation sends back a
hash of what the page showed; if the network changed meanwhile, the answer is 409 and the page
reads again. The gateway MAC must be known. A Wi-Fi path must have a password (§8, item 2). A path
with another router is not part of the confirmation. When the security is not known, the page says when
the next scan comes, or that `scan_s = 0` prevents it. "Yes, my new router" replaces `gateway_mac`.

**API.** `GET /api/home` gives `{state}` to `View`; SSID, router address and MAC only to `Owner`; 401 to
`Anonymous`. No other answer tells `Anonymous` the state: `GET /api/control` names "dialog or undo" to `Owner` only. `POST /api/home`
`{"on": true, "seen": "<hash>"}`, `{"on": false}` or `{"decline": true}`.

## 7. Threats of the access rules

| Attacker | What stops them | What stays |
|---|---|---|
| **LAN peer** (guest, neighbour, hacked device) without a key | Sees the sign-in page only. Home gives no access. A request needs 4 characters from its own screen, typed by the approver | Fills the 8 waiting places for minutes (known, web-pairing.md §4). Reads a key from plain HTTP traffic if it sees the traffic. A copied `full` key works until it is revoked, at home without an end date. It cannot make a `full` key; view keys that it approved go with it |
| **Copied SSID and router MAC** | No key, no access. A copy without a password is not home after a scan shows it (H7). A copy of the SSID alone gives `router_changed` | The badge shows "Home". A phone that opens linkwatch there gives its key to the copy. The host key never leaves the host |
| **Local non-root user on the host** | Loopback is not a credential. The owner token is 0640 `root:linkwatch`, the key file 0600. The link needs sudo and is not in a process list. Task 0575: the commands send the owner token only if the service user owns the listening socket, and else send nothing | **Until 0575**: can hold port 8080 while the service is stopped, answer the public marker (`/signin.css`) and get the owner token from a command; `web approve` has this gap today. The method of 0575 is not tested. **After 0575**: can still hold the port and get the key that a browser sends, and a person who types the owner token into its page gives it away. After a suspicion: `web token --new`. Can run a web page on another port of `127.0.0.1`: cookies ignore ports, so a visit there gives it the host key. A user in group `linkwatch` can read the owner token, as today |
| **Proxy on localhost** (reverse proxy, `tailscale serve`, port forward) | Its clients look like a host peer but have no `host` key and no owner token: no full approval, no link. Not home, also when the proxy forwards to the LAN address (§6, rule 2). Never blocked | The clients share limits (known). A person who sends the owner token, or a copied `host` key, through the proxy has host rights |
| **Lost phone** | Revoke its key; view keys that it approved go too. Not used at home for 90 days: ends alone. It never holds the owner token after §4 | Until the revoke it controls the measurement and approves view access. It can turn home mode off. It cannot revoke other `full` keys |
| **CSRF** | A POST with a cookie needs `Origin` = `Host` with the port, and JSON where it is an API. `SameSite=Lax`. Pages cannot be framed. `/open` needs a code that only root gets | Another port of the same host name is "same site" for a browser: only the `Origin` rule stops it, so it needs its own test |

## 8. Answers to "Not decided" of the mockup

1. **Move of old browsers**: §4 "Old cookies". Silent, in one page load, 90 days at most (question 2).
2. **Start from the app menu**: not a system password dialog now. A dialog needs a polkit action, a
   privileged helper and a way to give the link to the browser outside the process list. Proposal:
   a menu entry that opens `http://127.0.0.1:8080/` without rights. A signed-in browser just opens; a new
   one sees the command. Task 0574, p3. Not checked: a build for desktop environments.

   Password check of the Wi-Fi: **`ScanBss.security` is not always known.** It is absent when the access
   point entry has no capability field, there is no scan with `scan_s = 0`, and the first scan is 30 s after the
   start. Also, `classify_security` calls an encrypted network without a password (OWE, AKM 18) "WPA2",
   because it only looks for the RSN element. Task 0570 adds the label `OWE`. `Open`, `OWE`, `WEP` and
   "not known" cannot become home, each with its own text.
3. **Commands without a screen**: `sudo linkwatch web home` (state), `web home on` (shows the network,
   asks for `yes`; `--yes`), `web home off`. A new router uses `web home on` too: it names the change first.
   `web devices` lists all keys; `web guests` stays as another name. `web revoke <name>` takes every
   kind. **`web revoke --all` changes**: today it ends guests, then every key but `host`.
4. **Place of the home record**: §6. It is outside the session folders, and the support pack reads only
   those (test G10 covers `web-guests.toml` today; the same test gets `web-home.toml`). SSID and MAC go
   to no log line.
5. **Renewal and path**: once per day for each key. The first request at home on a new day moves
   `expires`, writes the file once and sends `Set-Cookie` with the same secret. Not each request: a page
   makes many, and each would be a disk write. Path of a request: §6.
6. **Values**, in `limits`:

   | Value | Reason |
   |---|---|
   | link 60 s | time to go from the terminal to the browser; a link in the scrollback is then useless |
   | undo 5 s | time to read one line and press; a wait that is short next to a measurement of hours |
   | block 600 s | twice the life of a code, so no rejected code comes back; a wrong "Reject" heals alone |
   | 32 blocked addresses | small table; the oldest goes |
   | 36 `full` and `view` keys, 4 `host` keys | today 20 guests; each private window that signs in with the token makes one. A 5th `host` key replaces the one with the oldest use |
   | home read at most 15 s old | 3 reads of the 5 s loop |

7. **The undo runs in the service.** `POST /api/control/session` with `"undo": true` makes one pending
   switch. A closed tab or a sleeping phone does not stop it: the text said "starts in 5 s", so it starts.
   Every owner browser sees it in `GET /api/control` and can cancel it. When the 5 s end, the service checks
   that the key is still valid. A service restart drops it. If the server does not see `home`, it
   answers 409 and the page shows the dialog.
8. **Texts**: the term is "measuring computer" / "вимірювальний комп'ютер" in all texts of access and
   home mode. Other UI texts keep "вимірювальний пристрій" (a change there is not part of 0564).

   | Key | English | Українською |
   |---|---|---|
   | badge | Home / Not home / Router changed | Удома / Не вдома / Роутер змінився |
   | request | A new device asks for access | Новий пристрій просить доступ |
   | code | First 4 characters of the code. Look at the screen of the new device. | Перші 4 символи коду. Подивіться на екран нового пристрою. |
   | let in | Let in / Reject | Впустити / Відхилити |
   | view on phone | Only the measuring computer gives full access. | Повний доступ дають лише на вимірювальному комп'ютері. |
   | no match | No waiting device shows this code. | Жоден пристрій, що чекає, не показує такого коду. |
   | offer | Is this your home network? | Це ваша домашня мережа? |
   | offer text | At home linkwatch does not ask again for devices that you already let in. | Удома linkwatch не перепитуватиме пристрої, які ви вже впустили. |
   | confirm | Make this network your home? New devices still ask once. | Зробити цю мережу домашньою? Нові пристрої все одно просять доступ один раз. |
   | open Wi-Fi | This Wi-Fi has no password, so it cannot be your home network. | Цей Wi-Fi без пароля, тому не може бути домашньою мережею. |
   | router | The Wi-Fi name is the same, but the router is different. Confirm only if you replaced it. | Назва Wi-Fi та сама, а роутер інший. Підтвердьте, лише якщо ви його замінили. |
   | undo | {point}: the new measurement starts in {n} s. | {point}: новий замір почнеться через {n} с. |
   | host sign-in | Confirm that this is your computer. Run this command and open the link that it shows: | Підтвердьте, що це ваш комп'ютер. Виконайте команду й відкрийте посилання, яке вона покаже: |

9. **QR for view access**: stays (§5).

Chosen here, not in the mockup: who may revoke what (§3), `127.0.0.1` in the link, no block of loopback.

## 9. Order of the work

One chain, one worker at a time: the tasks share `lw-web` files, so each depends on the one before it.
Only 0574 is free: it touches the package, and can start after 0567. Tests are at the lowest layer that
fails; each task has its `Rejects:` line.

| Step | Task | Model | Value for the owner |
|---|---|---|---|
| 1 | 0565 key file version 2 | Opus | – |
| 2 | 0566 own key for each browser | Opus | a lost phone can be revoked alone |
| 3 | 0575 token only to the socket of the service | Opus | the commands cannot give the token to another local user |
| 4 | 0567 `web open`, full access only on the host | Opus | the browser on the host signs in without the token |
| 5 | 0568 approve by 4 characters, reject (service) | Opus | – |
| 6 | 0569 access page | Sonnet | **first visible half: approvals in the UI on the host** |
| 7 | 0570 home rule, record, observation | Opus | – |
| 8 | 0571 home API, commands, renewal | Opus | sign-in at home does not end; works without a screen |
| 9 | 0572 home UI | Sonnet | set up at the host, badge, new router |
| 10 | 0573 5 s undo | Opus | **second visible half: no dialog for each measurement at home** |
| 11 | 0574 app menu entry | Sonnet | optional |

After step 6 the work can stop and is still useful. Steps 1 to 4 go into the same release: after 2 alone, a
phone can still give full access.

## 10. Owner questions

1. **"Away" and a phone.** The mockup text of 4A says that new devices then get in only on the host; the
   task also says that a phone can approve view access in both modes. Recommended: host only while away
   (as in the mockup), phone view approval in modes `off` and `home`. Reason: in a strange network the traffic
   of the phone is easy to capture.
2. **Old sign-ins.** Recommended: they move to own keys without a question, for 90 days, and the host page has
   "End old sign-ins". Alternative: every browser signs in once after the update. Reason: no new question,
   and the old cookies end by that date anyway.
3. **Address on the host.** The mockup shows `localhost:8080`. Recommended: the link uses `127.0.0.1:8080`.
   Reason: another local user can hold `localhost` on IPv6 and receive the key.
