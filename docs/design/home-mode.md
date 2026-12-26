# Home mode and the UI on the host (task 0564)

Status: approved by the owner, 2026-12-21. The owner then asked for "Full access for everyone" (§6), a change of
decision 1; the owner confirmed that such a device has no right over keys (§3). The rules E1-E7 were written after
that and are approved by review r3 (neon, 2026-12-21). Code: steps 1 to 6 of §9 (0565, 0566, 0575, 0567, 0568, 0569), the base (0570), the API, the commands and the renewal (0571), the service part of full access for everyone (0576), home mode in the UI (0572), the 5 s with "Cancel" (0573), and the app menu entry (step 12, 0574). Mockup and decisions 1A 2A 3A 4A: approved ([task 0564](../../tasks/0564-home-network-mode-and-host-ui.md)). ADR:
[0021](../adr/0021-own-key-for-each-browser-full-access-only-on-the-host.md). Builds on
[web-pairing.md](web-pairing.md) and [target-network.md](target-network.md). Code facts: master `83ecec78`.
Contract: §2 to §8 and §10. History: the tables of §9.
All addresses, MACs and names below are placeholders.

## 1. Result in short

**"Home" removes repeated questions. By default it never gives access: access needs a key.** The one exception
is a separate choice of the owner: full access for everyone on the home network (§6). It is off by default.

1. Each browser gets its own key: `host`, `full` or `view`. Each key can be revoked alone.
2. The browser on the measuring computer signs in with a one-time link from `sudo linkwatch web open`.
3. Only the host gives full access. A phone with full access can approve view access only.
4. The approver types the first 4 characters of the code. The page never receives the codes.
5. A person on the host confirms a network as home. At home a sign-in renews itself, and a new
   measurement starts after 5 s with "Cancel" in place of a dialog.
6. No new `Verdict`, cause or `Attribution`. No golden file changes.

## 2. Terms

- **host**: the measuring computer. **host peer**: a TCP client whose address is loopback, or is
  equal to the local address of the connection. Both exist only on the host itself. **own address**: any address of
  any interface of the host. Both addresses of a connection go through `to_canonical()` first: with `listen = "[::]"`
  an IPv4 client is `::ffff:192.0.2.50`, and `is_loopback()` is false for `::ffff:127.0.0.1`.
- **key**: a secret of one browser (cookie `linkwatch_token`, 26 characters, 130 random bits).
  The service stores only its SHA-256.
- **owner token**: the secret of `web-credentials.toml` or `[web] token`. Only root can show it.
- **host request**: a host peer with a `host` key, or a host peer with `Authorization: Bearer <owner token>`
  (the commands). A loopback address alone is never a host request.

## 3. Rights

`Role` stays `Owner`, `View`, `Anonymous` (ADR 0017), so guest masking does not change. `host`,
`full` and Bearer give `Owner`. A second request extension, `Caller { host: bool, key: Option<hash>, by }`,
holds the host request, the key and the way in (`key`, `old_cookie`, `bearer`, `everyone`).

| Action | Host request | `full` key, old cookie (§4), or Bearer from another address | `view` key | No key, "everyone" on (§6, E1-E7) |
|---|---|---|---|---|
| Read the UI; control the measurement | yes; yes | yes; yes | yes, masked; no | yes; yes |
| Approve `full` | yes | 403 | 403 | 403 |
| Approve `view` | yes | yes; not while "away" (§6, decision 1) | 403 | 403 |
| See waiting devices and keys; reject a waiting device | yes | yes | 403 | 403 |
| Revoke a key | any | `view` keys and its own | 403 | none, 403 |
| Revoke all keys but `host`; end old sign-ins (§4) | yes | 403 | 403 | 403 |
| Home mode on; confirm a new router; decline the offer; "everyone" on | yes | 403 | 403 | 403 |
| Home mode off; "everyone" off | yes | yes | 403 | yes |

- **"Everyone" gives no right over keys.** A device without a key has no name, so an approval would have no
  `approved_by`: the new key would stay after the choice ends, and no revoke would find it. It also needs no
  approval: each device on that network is in already. It gives `Owner` with `by = everyone`,
  so the handlers of keys and pairing look at `by`, not only at the role.
- No key, and "everyone" does not apply (`Anonymous`): every row is refused. `[web] view = "open"` allows
  only the masked read. It lets a GET without a key through the guard, so each new GET handler (`/api/home`, `/api/pair`, `/api/credentials`)
  refuses `Anonymous` itself with 401, as `credentials_list` does today.
- The revoke rows hold in the service: `POST /api/credentials/revoke` answers 403 with the reason, and
  removes nothing. Its body is one of `{"name": "..."}`, `{"all": true}` and `{"old_sign_ins": true}`.
- The owner token in `?token=` of an API path is Bearer from another address, also on the host.
- A `host` key counts only from a host peer. A copy is useless on another device, except through a proxy
  on the host (§7).
- A POST with a cookie must have an `Origin` equal to `Host` with its port. Only Bearer may omit it. The
  guard asks this for every route (`access::origin_refused`). `Origin: null` passes only with `Sec-Fetch-Site: same-origin`.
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
  works, no old cookie counts (the file could have said that they ended), the owner token as Bearer still works.
  Version 1 entries become `view` without an end date.
- `expires` equal to `created` means "no end date yet": the key was made, or imported from version 1, while
  the clock was not synced. The service writes now + 90 days at its first synced look, in the same write as
  `old_cookie_until`.
- A downgrade finds version 2 and calls the file bad. No old version can read `full` as `view` or the reverse.
- A new owner token still ends every key (ADR 0017 `owner` rule), `host` too.
- An approval by a key counts only while that key, `host` or `full`, is in the list at the claim (task 0567).
  A revoke takes a key out, and so does a new `web open`: in the same browser it replaces the key, and a 5th
  `host` key pushes out the one with the oldest use. The refusal says "is no longer signed in" for each (task 0568).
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
| Key list full, or 12 keys from old cookies already (task 0567: a client that drops `Set-Cookie`) | the old cookie works on; the access page says that the list is full |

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
   random bits, 60 s, one use. A new link replaces the old one. A `host` key cannot make a link (403): only
   root gets a code (§7). A copied `host` key can still approve a `full` key from the host. 60 s count by the monotonic or the wall clock, whichever says more.
3. It prints `http://127.0.0.1:8080/open?code=<code>`, the life, and for a host without a screen:
   `sudo linkwatch web approve <code of the new device>`. With `listen` on one address, it prints that address; with `[::]` it prints `[::1]`, the
   address whose listener the command checked.
4. `GET /open` from a host peer removes the link, sets a `host` key and answers 303 to `/#access`.
   A used code from a browser with a valid `host` key also goes to `/#access` (a browser can load a
   link twice). A new code there replaces the key of this browser. From another peer, with a `Host` that
   pairing refuses, or by `HEAD`: no key, and the link stays.

- The command starts no browser: the address would be in the process list, which other users can read.
- **`127.0.0.1`, not `localhost`** (§10, decision 3). A browser can try `[::1]` first for `localhost`. The
  service listens on IPv4 only (ADR 0014), so another local user can hold `[::1]:8080` and
  receive the code or the key. The cookie belongs to the name in the link. The sign-in page at
  `localhost` therefore links to the `127.0.0.1` address. No redirect: a proxy can send `Host: localhost`.
- The sign-in page shows the `web open` block first when the peer is a host peer and `Host` is a loopback name.

**Access page** (`#access`; button in the menu; hidden for `view`)

1. The service gives waiting devices without codes: `id` (random), `label`, `ip`, `path` (`iface`, `network`:
   the Wi-Fi name or null; `path` is null when the request came through no measured path) and `age_s`.
2. The person types 4 characters. `POST /api/pair/match {code}` gives the one matching device or 404.
   The page shows it, and only then enables "Let in". No request has a "Let in" button of its own.
   With two or more devices, each row has its own "Reject": it gives nobody access.
3. `POST /api/pair/approve {code, kind, id}` accepts 4 or 8 characters. Live codes differ in their
   first 4 characters: `new_entry` draws again on a match. `id` is optional: with it, the approval
   counts only for the device that the page showed, also when another one got the same 4 characters later.
4. `POST /api/pair/reject {id}` ends the request (state `rejected` for the waiting page) and blocks
   that address for 10 min. A blocked address keeps the token form. Not blocked: a loopback
   address, and the host address that the client connects to: a proxy on the host puts every client behind it. A proxy
   in a container has an address of its own and can be blocked. The answer says it with `blocked`, and the
   page chooses its text by it. States and block: ADR 0016.
5. `GET /api/pair`, `match` and `approve` give codes only to a Bearer host request (`web approve`). No
   answer to another owner holds a part of a code; only the default name `guest-<4 characters>` repeats
   what the approver typed. `/pair` takes 8 characters only: its page shows the code.
6. The device list has label, kind, last use and "Revoke". The host also gets "Revoke all" with one question,
   and "End old sign-ins". `GET /api/credentials` marks the key of the caller with `own`. An own key of kind
   `host` says that the browser is on the host: such a key counts only there. The page only hides what the
   service refuses.

**QR** (item 9): stays, for view access. The waiting page shows it after a button. `/pair` loses
"Full access" for every caller that is not a host request. The scan proves that the approver sees the screen.

## 6. Home mode

**Record** `<data_dir>/web-home.toml` (0600, atomic, service only): `version = 1`, `enabled`,
`gateway_mac`, `ssids` (at most 4), `confirmed` (date), `everyone_for` (below), `declined` (SHA-256 of SSID and MAC, at most 16).
One home for one host. A bad file means "off", one warning, a `check` WARN. Bad is also: `enabled = true` without
`gateway_mac` or `confirmed`, a `gateway_mac` that names no router (`mac_octets`), `everyone_for` with `enabled = false`, an unknown key or version. No error text shows a value.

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
changes", for a key that already exists. "Everyone" does not use this rule (E3). To set up is stricter: "not known" is refused.

`unknown` gives no home rights and no badge. A router restart gives it for a short time. A MAC from a permanent
neighbour entry (`ip neigh ... nud permanent`) is not known: it is the same on each network. A MAC that names no router is
not known too: the constant `02:00:00:00:00:00` of macOS, all zero, a group address, an empty text (`mac_octets`, task 0648).

Limit: the MAC is the one in the neighbour table of the kernel. When the cable goes to another network and the carrier
stays (a host behind a switch), or the Wi-Fi roams to another access point, the kernel can keep a dynamic entry for about 1 minute. For this time the path can still be `home`.

**Rule for one request.**

1. Host request (`host` key, or Bearer as in `web home`): the best state of all paths (`home`, then `router_changed`, `away`, `unknown`).
2. Else, if the peer is loopback or any own address: as rule 4. This is a local user or a proxy on the host. It can bind
   one own address and connect to another, so a compare with the local address alone is not enough. Its
   clients can be anywhere. If the list of own addresses is not known, also rule 4.
3. Else the path that owns the local address of the connection, if the peer is in the IPv4 subnet of
   that path. `serve_conn` has the socket, so it adds `local_addr` beside `ConnectInfo`. The local address must be in this
   subnet too: a second address of the interface in another subnet is rule 4, and so is an address on two interfaces.
4. Else (VPN, container bridge, IPv6): `away`; with home mode off: `off`.

Limit: Linux can accept a packet for the cable address on the Wi-Fi interface. If a guest Wi-Fi has the
same subnet, its client can then count as home. It gains a renewal of its own key, no access (E3 and E5 close this case for "everyone").
The same holds for clients of a proxy on another LAN device: the service sees only the address of the proxy.

**Observation.** `security_loop` reads the gateway MAC, subnet and SSID of each path every 5 s. It also
writes them to a new `Live` field with `#[serde(skip)]`. `lw-web` does not import `lw-sense`, so the field holds
all facts that the rules need, from one pass:

| Fact | For |
|---|---|
| read time of the pass, from a monotonic clock that also counts suspend (`CLOCK_BOOTTIME`), never the wall clock | H2, D13 |
| each path: interface, role, IPv4 address and prefix, gateway IP of the MAC, gateway IP of the default route, gateway MAC, SSID, joined BSSID | H1-H8, E2, E4 |
| each Wi-Fi path: password security `yes`, `no` or `not known`, from the kernel scan cache | E3 |
| interface name, IPv4 address and prefix of **every** interface address, virtual and USB tether too, from `getifaddrs` | rule 2, E5 |
| the flag "everyone is on", written by the web layer | tells `security_loop` to read the scan cache |

`list_candidates` is not a source for the fourth row: it leaves out virtual and tether interfaces. `in_subnet` is in
`lw-sense`; the overlap rule goes to `lw-core`.

**What `home` changes** without the choice "everyone". Nothing else.

| | Mode `off` | `home` | `away`, `router_changed`, `unknown` |
|---|---|---|---|
| Key life | 90 days from creation, fixed | each use moves the end to now + 90 days | the end stays |
| New measurement | dialog | 5 s with "Cancel" | dialog |
| View approval on a phone | yes | yes | no, host only |
| Host page | offer to set up | card "on" | card "not home", or "is this your new router?" |

**Full access for everyone** (owner 2026-12-21, changes decision 1). A second choice on the host, off by
default. With it, every device on the home network has full access without a code. Without it, home mode
works as in the mockup.

It is the field `everyone_for = "<owner fingerprint>"` in the record (the form of `owner` in §4). Absent, or
another owner token = off. Home mode off, "Yes, my new router", "Revoke all" and `web token --new` end it,
and it never comes back alone.

**State table: cable and Wi-Fi in one home subnet.** This is the usual host. The cable address is C =
192.0.2.10, the Wi-Fi address W = 192.0.2.11, the subnet 192.0.2.0/24, the router 192.0.2.1. The kernel can take a
packet for C on the Wi-Fi interface, and the service does not see which interface took it. So, **while two
paths share a subnet, the answer for C and for W is the same**, and the weaker path decides. The table is for a
request without a key while the choice is on:

| # | Paths of the host | Peer | To C | To W |
|---|---|---|---|---|
| D1 | both `home`, Wi-Fi password known | LAN device 192.0.2.50, on cable or Wi-Fi | yes | yes |
| D2 | as D1 | C, W or any other address of the host (local user, proxy on the host, container with the host network) | no | no |
| D3 | as D1 | loopback | no | no |
| D4 | as D1 | the router, 192.0.2.1 | no | no |
| D5 | cable `home`; Wi-Fi in the same subnet with security not known, `Open`, `OWE`, `WEP` or an unknown AKM | 192.0.2.50 | no | no |
| D6 | cable `home`; Wi-Fi in the same subnet but not `home` (guest SSID, other router) | 192.0.2.50 | no | no |
| D7 | Wi-Fi `home`, password known; cable in the same subnet but not `home` | 192.0.2.50 | no | no |
| D8 | cable `home`; Wi-Fi in another subnet, 198.51.100.0/24, any state but `home` | 192.0.2.50 | yes | no |
| D9 | as D8 | 198.51.100.50 | no | no |
| D10 | cable `home`; Wi-Fi without an IPv4 address | 192.0.2.50 | yes | – |
| D11 | Wi-Fi `home`, password known; cable without an IPv4 address | 192.0.2.50 | – | yes |
| D12 | as D1, and a third interface overlaps the subnet (virtual, USB tether, not measured) | 192.0.2.50 | no | no |
| D13 | router MAC of one path in the subnet not known, or the facts are older than 15 s | 192.0.2.50 | no | no |
| D14 | as D1 | other subnet, VPN, container, IPv6 | no | no |
| D15 | as D1, D8 or D10, and the route to the peer leaves by another interface (a VPN with a more specific route inside the home subnet) | 192.0.2.50 | no | no |

D8 and D10 are safe although the kernel can take a packet for C on the Wi-Fi interface: the answer goes out by the
route of the subnet, the cable, so the TCP connection does not complete. This is from the routing rules, not from a test. It is true only if no
more specific route exists, so E5 checks the route to the peer (D15).

Cost: a Wi-Fi fault on this host (router MAC or security not known for some seconds) also stops keyless access
on the cable. An open page then tries again before it shows the sign-in page (0572).

Here the home rule gives access. So the rule is stricter than H1-H8, and each unknown fact means "no":

| # | A request without a valid `host` or `full` key gets the "everyone" column of §3 only if |
|---|---|
| E1 | the choice is on, and the service has a token (not `Access::Open` or `Locked`) |
| E2 | request rule 3 applies and gives `home`. So: no loopback, no own address, no proxy on the host, no VPN, no bridge, no IPv6 |
| E3 | the path of the request, **and each other Wi-Fi path with an overlapping IPv4 subnet**, has a password if it is Wi-Fi: the kernel scan cache, read in the same 5 s pass as SSID and MAC, has an entry that the kernel marks as associated (`ScanBss.associated`) with the joined BSSID; only this entry counts, and **every** AKM in its RSN and WPA elements is a known password AKM (PSK or SAE family). One open (OWE), 802.1X or unknown AKM, an empty or cut list, `Open`, `WEP` or no entry = no |
| E4 | the peer is not the gateway address of any path with an overlapping IPv4 subnet: a router that hides its VPN or guest clients behind its own address shows this one. `[targets] gateway` can name another address than the default route, so the peer must be neither; one that is not known = no |
| E5 | each other interface with an overlapping IPv4 subnet, measured or not, is a path that is `home` too (and passes E3). **The route from the local address back to the peer** leaves by one of these `home` paths, without a gateway; with two paths the kernel may choose either. The kernel answers this for each request (`RTM_GETROUTE`, so policy routes count too). Other interface, error or no answer = no |
| E6 | `Host` is present, its name is not empty, and `host_allowed` accepts it (today it takes an empty name and `:8080`; a bracketed IPv6 address passes, and is no name that can be rebound); no `Forwarded`, `X-Forwarded-For`, `X-Real-IP` or `Via` header (a proxy on another device) |
| E7 | a request that is not GET or HEAD has an `Origin` equal to `Host`, and JSON where it is an API. A GET or HEAD of the API has no `Origin`, or this one |

- **Old scan.** `last_scan` (up to 30 min old, none with `scan_s = 0`) does not count for E3. The pass reads
  the cache of the kernel and starts no scan, so it puts no load on the air. It runs only while the choice is on.
  By the source of the kernel, the cache has the joined access point from the join on, also with `scan_s = 0`
  ([task 0576](../../tasks/0576-full-access-for-everyone-at-home.md), "Verify first"). Not tested on a real host (task 0601).
- **Cable.** There is no security type. The router MAC alone decides (H3).
- A device with a `view` key, or with an ended or revoked one, gets full access too: it could delete its
  cookie. It gets no key and no cookie, so nothing stays when the choice ends.
- A valid `full` key stays a `full` key, with its own rights and renewal.
- The next request after the end of the choice gets the sign-in page. An open live stream ends within 1 s.
  A change of the network counts after 15 s at most (H2), but see the limit of the neighbour table above: about 1 minute.
- The browser on the host still needs its link: other local users have the same address.

**The UI shows it.** While the choice is on, the badge of every page says "Home · open to all", also on a
device without a key. One exception: a narrow page on the host while the host is not at home (see "As built in 0572" below). The card has "Turn off". It does not say since when: the record has no day of the choice. The access page says that a revoked device
still gets in on this network. `web home` and `linkwatch check` say it too.

**Set up.** The host page shows the networks that the service sees now. The confirmation sends back a
hash of what the page showed; if the network changed meanwhile, the answer is 409 and the page
reads again. The gateway MAC must be known. A Wi-Fi path must have a password (§8, item 2). A path
with another router is not part of the confirmation. When the security is not known, the page says when
the next scan comes, or that `scan_s = 0` prevents it. "Yes, my new router" replaces `gateway_mac`.

**API.** `GET /api/home` gives `{state}` to `View`; SSID, router address and MAC only to `Owner`; 401 to
`Anonymous`. No other answer tells `Anonymous` the state: `GET /api/control` names "dialog or undo" to `Owner` only. `POST /api/home`
`{"on": true, "seen": "<hash>"}`, `{"on": false}`, `{"decline": true}`, `{"everyone": true, "seen": "<hash>"}` or `{"everyone": false}`.
The answer also says how this browser got in (`host`, `full`, `view`, `everyone`).

As built in 0571: rights are state table 5 in `lw-web` `caller.rs`. `seen` is the SHA-256 of what would be
saved: the kind of change, the router MAC and the Wi-Fi names. An offer has one router: that of a path at home, then
that of a home Wi-Fi with another router, then the cable, then the Wi-Fi. A server without a token answers 403, a locked one 401.
A failed write of the record is a 500 and the old state stays. A renewal that is not saved sends no cookie,
and so does a request that ends its own key. Each answer with the cookie of a key has `Cache-Control: no-store`. A refused view approval has a
`code`: `not_home` or `old_sign_in`.
A bad file: "on" replaces it, "off" and "Revoke all" write a record that is off, "decline" is refused.

As built in 0576. The rules E1-E7 are one function, `HomeView::everyone` in `lw-core`; `lw-web` `everyone.rs` gives it
the request, the owner token and the route.

- **Order.** All rules without the route come first. Only when they hold, the kernel is asked: on a blocking thread, without a
  lock, 500 ms at most, 4 questions at the same time. Then all rules again with the facts of that moment.
- **A cookie is not compared with the owner token while E1-E7 hold.** Else a right owner token in a cookie would get another
  answer than a wrong one, and no wrong one is counted. So a browser with an old cookie (§4) is `everyone` too, and gets
  its key when the choice has ended.
- **`Authorization` in any form, or `?token=` with any value**, is a try of the token: right = as before, wrong = no access.
- **"Everyone on" is for the saved home**: `seen` is the SHA-256 of the saved router MAC and Wi-Fi names
  (`details.saved.seen`). It also works while the host is not at home. Access starts with the next 5 s pass.
- **A live stream without a key** uses the places of a guest, so the owner keeps the reserved ones. The rules are asked at its start
  and every 400 ms.
- **The service looks at the record and the token every second**, also without a request. The choice of another owner token
  ends in the file. A token file that cannot be read keeps the last good token, so it keeps the choice.
- **`POST /api/router/probe` without a key** takes only the router of the path that the request came in on (its `gateway_ip`),
  also as the default. Another host, or a router that is not known, is a 403 before the rate limit. Else a device could make the
  service look at the ports of its own host, of its containers and of its VPNs, and try a sign-in there.
- **A request that passed the guard ends normally** when the choice ends in this moment.
- "Revoke all" that cannot write the record is a 200 with `everyone_stays: true`; the command ends with exit code 1.
- The record has no time of the choice: `confirmed` is the day of the home network.

As built in 0572. The state table of the UI (state × choice × `via`) and its hard cases are at the top of
`src/web/ui/test/home.mjs`.

- **What the page reads.** `GET /api/home` every 5 s while the page is visible. An open reader (`view = "open"`) does not ask it, because the
  401 would open the sign-in page. A page asks `/api/pair*` and `/api/credentials*` only after it knows that this browser has a key.
- **A question keeps the network that it showed.** "Yes" sends the `seen` of the question. When the `seen` of now differs, "Yes" is off. After a
  409 the page shows the state of now and sends nothing again.
- **A new router also asks once more**: the button opens the question with the old and the new MAC.
- **"Home · open to all" is there in each state.** When the state is not `home`, the mark has the warning colour and a page of 768 px or more also shows the state.
  A narrower page has no place for both. On the host it shows the state in place of "open to all", because nobody gets in without a sign-in then;
  the card says that the choice is on. Each other device keeps "Home · open to all": its state is that of its own request. A phone through a VPN is
  `away` while the home network is open to all. The host keeps it too when its state is old (below).
  On the host the card and the access page then say that nobody gets in without a sign-in now.
- **An old state.** After 16 s without a good answer of `/api/home` the mark loses its colour, and the card says that the state can be old. While
  home mode is off there is no mark, so only the card says it.
- **A double click** cannot confirm a question: for 500 ms after the buttons change, a mouse or touch click in the dialog does nothing. The time of the click counts, not the time when a busy page handles it.
- **The wait without a key**: at the first 401 the page stays, shows a line with "Sign in now" and asks `/api/home` every 2 s. After 30 s of 401 it
  opens the sign-in page. No answer, a 429 or a 5xx is no 401: it asks on. When this browser saw that the choice is off, it does not wait.

As built in 0573 (§8 item 7). The state table is in the [task file](../../tasks/0573-undo-in-place-of-the-dialog-at-home.md); the code is
`lw-web` `api/undo.rs` and `src/web/ui/src/undo.ts`.

- **One rule, asked two times**: for the new request and at the end of the 5 s. The owner token is the same, control is on, the way in of the
  browser still counts, and the state of its request is `home`.
- **One place.** While a switch waits or starts, each other new measurement gets 409, also one without `undo`.
- **`POST /api/control/cancel` `{"id": n}`** from any owner. The id is random, so the page of a time before a restart cancels nothing. A second
  cancel gets the same answer. After the start the answer is 409, and the new session goes on.
- **The limit of 10 s counts from the start of a switch.** A switch that was cancelled or refused made no session, so it does not use the limit.
- **How it ended** stays in `GET /api/control` for 1 h or until the next new measurement. So a start that failed after the tab closed is still
  shown to each owner. The journal has a line too. After 60 s without an answer the end is `unknown`, not `failed`: the run loop has the
  switch and can still start it, so the page says to look at the point that is measured now.
- **`GET /api/control` has `undo` for an owner only**, at home or not. Its absence says that the browser is no owner, and nothing about the network.
  The live stream sends `event: control` to owners only, without data: the page then reads the state.
- **The answer has the time that is left**, not a time of day: the clock of a browser can be wrong.
- **The page** has one line over each view with one button: "Cancel", then "Close". The countdown is text without a live region; a screen reader hears
  each state once. The dialog to choose the point stays; at home its button is "Start" and the question is gone.
- **Known limit**: while another dialog is open in a browser, its line is behind that dialog. Esc closes the dialog.

## 7. Threats of the access rules

| Attacker | What stops them | What stays |
|---|---|---|
| **LAN peer** (guest, neighbour, hacked device) without a key | Sees the sign-in page only. Home gives no access without the choice "everyone". A request needs 4 characters from its own screen, typed by the approver | Fills the 8 waiting places for minutes (known, web-pairing.md §4). Reads a key from plain HTTP traffic if it sees the traffic. A copied `full` key works until it is revoked, at home without an end date. It cannot make a `full` key; view keys that it approved go with it. **With "everyone" on, each device on the network has full access**, a hacked camera or a visitor too. It reads all data and controls the measurement; it gets no key and no right over keys |
| **Copied SSID and router MAC** | No key, no access. A copy without a password is not home after a scan shows it (H7). A copy of the SSID alone gives `router_changed` | The badge shows "Home". A phone that opens linkwatch there gives its key to the copy. The host key never leaves the host. **With "everyone" on**, a copy gives full access to each device on it, but only if the host joins it: on Wi-Fi the copy must also know the password (E3 refuses a copy without one); on a cable the copied MAC is enough |
| **Local non-root user on the host** | Loopback is not a credential. The owner token is 0640 `root:linkwatch`, the key file 0600. The link needs sudo and is not in a process list. The commands send the owner token only on a connection that the service user (the owner of the data directory) accepted, or root when root also listens on the port, and only when no other user has a listener that can take it; else they send nothing (task 0575, `/proc/net/tcp` and `tcp6`) | Can block these commands: hold port 8080 while the service is stopped, or listen on `[::]:8080` for IPv6 only beside a service on `0.0.0.0`. The command then names the user id and sends nothing. A program that **root** put on the port and that passes the connection on (a container port, a proxy) counts as root. Limit when **root started the service by hand**: a socket that the kernel accepted for another user (`AF_SMC`) shows user id 0 too, so a user who takes the connection in this way while that service stops and starts again between two checks gets the token; the installed service runs as `linkwatch` and refuses it. Can still hold the port and get the key that a browser sends, and a person who types the owner token into its page gives it away. After a suspicion: `web token --new`. Can run a web page on another port of `127.0.0.1`: cookies ignore ports, so a visit there gives it the host key. With it, it can approve a `full` key, which stays after the revoke of the host key: revoke the host key, then the unknown keys, or `web token --new`. A user in group `linkwatch` can read the owner token, as today |
| **Proxy on localhost** (reverse proxy, `tailscale serve`, port forward) | Its clients look like a host peer but have no `host` key and no owner token: no full approval, no link. Not home, also when the proxy forwards to the LAN address (§6, rule 2), also from another own address, and never "everyone" (E2, D2). Never blocked | The clients share limits (known). A person who sends the owner token, or a copied `host` key, through the proxy has host rights |
| **Proxy or VPN on another LAN device** | E4 and E6 refuse the router address and the usual proxy headers | A proxy that sends no such header and an address as `Host`, or a VPN box that hides its clients behind its own address, looks like a LAN device. **With "everyone" on, its clients have full access from anywhere** |
| **Lost phone** | Revoke its key; view keys that it approved go too. Not used at home for 90 days: ends alone. It never holds the owner token after §4 | Until the revoke it controls the measurement and approves view access. It can turn home mode off, also when it is not at home (coordinator 2026-12-22: this stays). Then the row "not home" of §6 does not hold any more, and it approves view access from any place. So this row stops a mistake, not a person who has a `full` key. It cannot revoke other `full` keys. **With "everyone" on, a revoke does not keep it out of the home network**: change the Wi-Fi password or turn the choice off |
| **CSRF** | A POST with a cookie needs `Origin` = `Host` with the port, and JSON where it is an API. `SameSite=Lax`. Pages cannot be framed. `/open` needs a code that only root gets | Another port of the same host name is "same site" for a browser: only the `Origin` rule stops it, so it needs its own test. **With "everyone" on there is no cookie, so `SameSite` protects nothing**: E7 alone stops a POST, and a GET of the API with a foreign `Origin`. A page on the internet can still cause GET requests without an `Origin` (an image, a link); it cannot read the answers, but they cost work on the host |
| **DNS rebinding** (a web page whose domain changes to the address of the host) | Today: a page under a foreign domain has no cookie. The guard checks `Host` only without a token and for a read with `view = "open"`; a request with a key has no `Host` check. `same_origin` does not help: the foreign domain is in `Origin` and in `Host`. A missing or empty `Host` passes. **With "everyone" on, E6 is the only defence**: `Host` must be present, not empty, and pass `host_allowed` for every method | `host_allowed` takes each IPv4 address, `localhost`, each name without a dot and `.local`, `.lan`, `.home.arpa`, `.internal`. Who controls such a name in the home network (router, local name service) can do it; a device there has full access anyway |

## 8. Answers to "Not decided" of the mockup

1. **Move of old browsers**: §4 "Old cookies". Silent, in one page load, 90 days at most (§10, decision 2).
2. **Start from the app menu**: not a system password dialog now. A dialog needs a polkit action, a
   privileged helper and a way to give the link to the browser outside the process list. Proposal:
   a menu entry that opens `http://127.0.0.1:8080/` without rights. A signed-in browser just opens; a new
   one sees the command. Task 0574, p3. Not checked: a build for desktop environments.

   Password check of the Wi-Fi: **`ScanBss.security` is not always known.** It is absent when the access
   point entry has no capability field, there is no scan with `scan_s = 0`, and the first scan is 30 s after the
   start. Also, `classify_security` calls an encrypted network without a password (OWE, AKM 18) "WPA2",
   because it only looks for the RSN element, and it ignores OWE when PSK or SAE is in the same list. Task 0570 adds the label `OWE`
   and a separate answer "password: yes, no, not known" for E3. `Open`, `OWE`, `WEP` and
   "not known" cannot become home, each with its own text.
3. **Commands without a screen**: `sudo linkwatch web home` (state), `web home on` (shows the network,
   asks for `yes`; `--yes`), `web home off`, `web home everyone on|off`. A new router uses `web home on` too: it names the change first.
   `web devices` lists all keys; `web guests` stays as another name. `web revoke <name>` takes every
   kind. **`web revoke --all` changes**: today it ends guests, then every key but `host`, and the choice "everyone".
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
   that the key is still valid (without a key: that the choice and the path still hold). A service restart drops it. If the server does not see `home`, it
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
   | everyone | Full access for everyone on the home network | Повний доступ усім у домашній мережі |
   | everyone hint | No codes. For a network where only you are, or when you do not mind who controls linkwatch there. | Коди не потрібні. Для мережі, де тільки ви, або коли вам байдуже, хто в ній керує linkwatch. |
   | everyone off | Only devices that you let in | Лише пристрої, які ви впустили |
   | everyone badge | Home · open to all | Удома · доступ усім |
   | everyone, access page | Everyone on this network has full access. A device whose access you revoke still gets in here. | У цій мережі повний доступ мають усі. Пристрій, у якого ви забрали доступ, тут усе одно ввійде. |
   | open Wi-Fi | This Wi-Fi has no password, so it cannot be your home network. | Цей Wi-Fi без пароля, тому не може бути домашньою мережею. |
   | router | The Wi-Fi name is the same, but the router is different. Confirm only if you replaced it. | Назва Wi-Fi та сама, а роутер інший. Підтвердьте, лише якщо ви його замінили. |
   | undo | {point}: the new measurement starts in {n} s. | {point}: новий замір почнеться через {n} с. |
   | host sign-in | Confirm that this is your computer. Run this command and open the link that it shows: | Підтвердьте, що це ваш комп'ютер. Виконайте команду й відкрийте посилання, яке вона покаже: |

9. **QR for view access**: stays (§5).

Chosen here, not in the mockup: who may revoke what (§3), `127.0.0.1` in the link, no block of loopback, the end of "everyone" with a new token or "Revoke all" (§6).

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
| 9 | 0576 full access for everyone (service, done) | Opus | no codes at home, with the command |
| 10 | 0572 home UI (done) | Sonnet | set up at the host, badge, new router, the choice "everyone" |
| 11 | 0573 5 s undo | Opus | **second visible half: no dialog for each measurement at home** |
| 12 | 0574 app menu entry (done) | Sonnet | optional |

After step 6 the work can stop and is still useful. Steps 1 to 4 go into the same release: after 2 alone, a
phone can still give full access.

## 10. Owner decisions on this spec (2026-12-21)

1. **"Away" and a phone**: host only while away. In modes `off` and `home` a phone can approve view access.
   Reason: in a strange network the traffic of the phone is easy to capture.
2. **Old sign-ins**: they move to own keys without a question, for 90 days at most. The host page has "End
   old sign-ins". Reason: no new question, and the old cookies end by that date anyway.
3. **Address on the host**: the link uses `127.0.0.1:8080`, not `localhost:8080` as in the mockup. Reason: another
   local user can hold `localhost` on IPv6 and receive the key.
4. **Full access for everyone at home** (changes decision 1 of the mockup): a separate choice, off by default,
   turned on only on the host. In the words of the owner: "full, with a separate choice (only me, or I do not
   care)". The rules are in §6; the owner confirmed the narrow rights over keys (§3).
