# Access model: credential kinds, rotation, more devices, sign-in without sudo, audit log (task 0441)

Status: built in part, in another form. Built: the owner token and the sign-in page (0439, 0440), pairing by code and QR and view-only access ([web-pairing.md](web-pairing.md)),
own named keys with their own revocation (0565, 0566) and the page "Access" (0569). [home-mode.md](home-mode.md) (task 0564, ADR 0021) replaces §3 v2 and §5.
Still a design: only the parts that are not built. History: §9 (except point 4) and §10. §4 has a note on the state today.
Not built and no open task: the kind `api`, the audit log (§6), `[web] listen_interfaces` and `[web] hosts` (§7). Owner decisions of 2026-12-08 (task 0441) are
final; this document builds on them. The 1.0 step: [web-token.md](web-token.md) (task 0440).

## 1. Scope

| Item | When |
|---|---|
| Automatic owner token, sign-in page, 90-day cookie | 1.0 (0439, 0440) |
| One-time link or QR from a signed-in owner | first item after 1.0 |
| Named credentials, one secret each, revoke one alone | after 1.0, with the audit log |
| Kinds: owner, view, API | with named credentials |
| Audit log (who, when, what) | with named credentials |
| Per-interface listen | after 1.0, separate task |
| HTTPS, passkeys | later, if at all |

Not planned: logins, passwords, user accounts, more kinds than three.

## 2. Terms

- **credential**: a name, a kind and one secret. A device or a person holds it ("phone",
  "technician"). One credential can be revoked without touching the others.
- **kind**: what a credential may do.
  - `owner`: read everything, control the measurement, make and revoke credentials.
  - `view`: read the UI and the GET API. No control, no credential management.
  - `api`: the same rights as `view` plus control, through `Authorization: Bearer` only; no
    cookie, so a browser cannot use it. For scripts (owner question 2 for the exact rights).
- **one-time code**: a short-lived, single-use secret that a person exchanges for a new credential.

## 3. Credential file: v1 (1.0) to v2

v1 is in web-token.md §3: `version = 1`, exactly one `[[credential]]` of kind `owner`.

v2 (after 1.0):

```toml
version = 2

[[credential]]
name = "owner"
kind = "owner"
secret = "<26 characters>"          # v1 style, kept so `web token` can still show it
created = "2026-12-08T10:00:00Z"

[[credential]]
name = "phone"
kind = "view"
secret_sha256 = "<64 hex>"          # new credentials store only a hash
created = "2027-01-10T18:00:00Z"
made_by = "owner"
last_used = "2027-01-11T07:30:00Z"  # written at most once per hour per credential
```

Changes from v1 and why they need `version = 2`:

- More than one credential, kinds `view` and `api`: a 1.0 reader that ignored them would give
  `owner` rights to a `view` secret. The 1.0 reader rejects anything but one owner (v1 rules).
- `secret_sha256`: the server shows a new secret once, at creation, and keeps only its hash.
  The `owner` credential from v1 keeps `secret` so `sudo linkwatch web token` works as before.
  `--new` in v2 writes the owner with `secret` too (the device command must show it).
- Revocation deletes the entry. No `revoked` flag, so there is no field that an old reader
  could ignore.

**Migration v1 to v2**: the first write that needs v2 (making the second credential) rewrites
the file as v2, atomically, with the v1 owner entry unchanged. Reading v1 stays supported for
ever. A downgrade to 1.0 with a v2 file: the 1.0 reader sees `version = 2`, treats the file as
bad (web-token.md decision 9): the UI shows the sign-in page and control is off; the
measurement continues. `sudo linkwatch web token --new` on 1.0 then writes a v1 file and the
extra credentials are lost; the command must warn before it overwrites a v2 file (a 1.0
requirement, tested in 0440).

`[web] token` in the config stays a legacy owner credential named `config`. It cannot be
revoked from the UI; it wins over the file as in 1.0.

## 4. Cookie: unchanged

1.0 cookie: `linkwatch_token=<secret>`. It stays so. The server finds the credential by the
secret: constant-time compare against each `secret`, and a SHA-256 of the cookie value
compared against each `secret_sha256`. The match gives the name and the kind, for rights and
for the audit log. Revoke = delete the entry = the cookie fails on the next request (the
0439 page "the saved token no longer works").

Why not a server session id: a session table is state that must survive restarts and be
cleaned; the credential already is the session. With tens of credentials at most, the
lookup cost is nothing.

Today ([home-mode.md](home-mode.md) §4): each browser has its own key. An old cookie with the owner token
gets a new `full` key. Old cookies end after 90 days.

## 5. Sign-in without sudo: one-time link or QR (first after 1.0)

1. A signed-in owner opens "Add a device" in the UI. The person types a name ("phone") and
   picks a kind (`view` or `owner`).
2. The server makes a one-time code: 16 base32 characters (80 bits), valid 10 minutes,
   single use, kept in memory only (a restart cancels it). At most 5 open codes.
3. The UI shows a QR and the link `http://<address>:8080/join?code=<code>`. The address is the
   one the owner's browser used (the `Host` header), so the phone gets an address that worked.
4. The phone opens the link. The server checks the code, makes the credential, sets the
   cookie with the new secret, redirects to `/` without the code (as 0439 does for `?token=`).
5. The audit log records "owner made phone (view) through a one-time code".

The device terminal can also show a one-time QR (`sudo linkwatch web join --name phone`);
then the 1.0 terminal QR of the permanent token (if the owner accepts it in 0440) is retired.

Risk: the QR is a secret for 10 minutes. A person who photographs it first gets the device.
The owner sees the new credential in the list and can revoke it.

## 6. Audit log

- File: `<data_dir>/access-log.jsonl`, owner `linkwatch`, mode 0640. Not in the session
  folders: it is not network evidence and it must never reach a support pack.
- One line per event: time (UTC), credential name, kind, event, source IP, result.
- Events: sign-in (first use of a cookie per 24 h, not each request), control action
  (start, stop, switch session, speed test), credential made, credential revoked, one-time
  code made and used, failed sign-in (rate limited: at most 1 line per IP per minute).
- Size: rotate at 1 MiB, keep 4 files (named constants with reasons in `limits`).
- Shown in the UI to `owner` only. The support report never includes it.
- It holds LAN IPs, so it is private data: never in fixtures or commits.

## 7. Listen and networks after 1.0

- `[web] listen_interfaces = ["eth0", "wlan0"]` as an alternative to `listen`: the service
  listens on the addresses of these interfaces and follows address changes through netlink.
  It answers the guest-network and VPN exposure of web-token.md §7 point 6.
- `[web] hosts = [...]` for router DNS names (web-token.md owner question 3).

## 8. Later, if at all

- **HTTPS**: a self-signed certificate gives browser warnings on every phone, so it does not
  help a home user. A trusted certificate needs a public domain name. Not planned.
- **Passkeys**: need HTTPS with a trusted certificate and a stable domain. Not planned.

## 9. User scenarios after 1.0

1. **A second phone** (owner signed in on a computer): Add a device → name "phone-2", kind
   `view` → scan the QR → the phone opens the UI read-only. No sudo.
2. **A technician for one visit**: the owner adds "technician" (`view`), and revokes it after
   the visit. The owner's own devices stay signed in.
3. **A lost phone**: the owner revokes "phone" in the UI. The phone's cookie fails at the
   next request.
4. **Everything leaked**: `sudo linkwatch web token --new` replaces the owner secret. A new
   owner token ends every key, the `host` key too ([home-mode.md](home-mode.md) §4; ADR 0017).
5. **Address change, internet outage, several networks**: the same as web-token.md §7; one
   difference: `listen_interfaces` (§7) can keep the guest network closed.

## 10. What 1.0 (0440) must contain so this works without a break

1. The token file is TOML with `version = 1` and `[[credential]]` entries with `name`,
   `kind`, `secret`, `created`.
2. The 1.0 reader rejects any other `version` and any unknown key (no silent widening).
3. The cookie holds only the secret; the server finds the credential by the secret.
4. `--new` warns before it overwrites a file it cannot read as v1.
5. The secret alphabet and length rule are the `web.token` rule, so a config token and a
   file secret are interchangeable.

## 11. Owner questions

1. Kind of a credential made with a one-time code: default `view`? Recommended: yes, `view`
   is the default and `owner` needs one more click. Reason: most extra devices only watch.
2. `api` rights: control too, or read only? Recommended: read only plus speed test, no
   session switch. Reason: a leaked script token then cannot stop a multi-day run.
3. Audit log in the UI for 1.x, or only as a file? Recommended: file first, UI page in the
   same release as named credentials. Reason: the file is cheap; the page needs the owner kind.
