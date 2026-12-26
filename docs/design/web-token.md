# Web token: automatic token, device command, home-network listen (task 0440)

Status: built (ADR 0014, tasks 0439 and 0440). ADR 0021 and [home-mode.md](home-mode.md) change parts of it.
Contract: §2 to §6, where ADR 0021 and home-mode.md do not replace them. History: §9 and §10.
Later work (named credentials, one-time links, audit log): [access-model.md](access-model.md).

## 1. Goal

After `apt install`, a person opens the UI from a phone or a computer on the home network.
The person gets the token with one command on the device. No manual token in the config.

## 2. Decisions

1. **Token file**: `/etc/linkwatch/web-credentials.toml`, mode 0640, owner `root:linkwatch`.
   It is not a conffile: dpkg never replaces or deletes it. `purge` deletes it (postrm).
2. **Token**: 26 characters of lowercase base32 (`a-z2-7`), 130 random bits, from the OS
   random source (`getrandom` 0.3, already in `Cargo.lock`; it becomes a direct dependency of
   `lw-config`). Lowercase without `0 1 8 9`: easy to type on a phone. It passes the existing
   rule `web.token`: 16+ characters of `[A-Za-z0-9_-]`.
3. **Priority**: `[web] token` in the config wins. Then the token file. Then no token.
4. **Install** (postinst, first install only, `$2` empty): if the file does not exist, make
   it. The postinst never prints the token: apt and unattended upgrades write the output to logs.
   It prints: `web UI token: sudo linkwatch web token`.
5. **Upgrade** (postinst, `$2` set): never makes, changes or prints the token file. Reason:
   see §4 (an upgrade must not change the listen address).
6. **Device command**: `sudo linkwatch web token` shows the token and the sign-in addresses.
   `sudo linkwatch web token --new` replaces it. Details: §5.
7. **Listen default**: `[web] listen` becomes optional. When it is absent and the token comes
   from the token file, the service listens on `0.0.0.0:8080`. In all other cases the default
   stays `127.0.0.1:8080`. An explicit `listen` always wins. "Comes from the token file"
   means the file exists and no config token is set; a broken file does not move the listener.
8. **No restart for a new token**: the web layer reads the token file again when its
   modification time or size changes, at most once per 2 s (`limits::TOKEN_FILE_RECHECK_S = 2`,
   reason: a person who ran `--new` waits less than one page reload; one `stat` per 2 s is free).
   Reason: a restart makes a gap in the measurement, and the service runs no subprocesses.
9. **Bad token file** (wrong format, wrong mode, unknown `version`): the service starts. It
   keeps the last good token when it had one; at start it has none, so the sign-in page is
   shown to everyone and control is off. It logs one warning per change. `linkwatch check` gives a
   `FAIL` line with a `fix:` line. Reason: a broken file must not stop the measurement and
   must not open the UI.
10. **Packaged config**: `packaging/linkwatch.toml` drops the `listen` line and explains the
    automatic token. `examples/linkwatch.toml` documents `listen` and `token` as overrides.
11. **IPv4 only by default** (`0.0.0.0`, not `[::]`): a global IPv6 address can be reachable
    from the internet when the router firewall lets it. A person who wants IPv6 sets `listen`.

## 3. Token file format (v1)

TOML, so it can grow to named credentials (access-model.md §3) without a break:

```toml
# linkwatch web credentials. Secret: do not share or commit this file.
# Show: sudo linkwatch web token    Replace: sudo linkwatch web token --new
version = 1

[[credential]]
name = "owner"
kind = "owner"
secret = "<26 characters>"
created = "2026-12-08T10:00:00Z"
```

Rules for the 1.0 reader (all tested, §8):

- `version` is required. A value other than `1` is a bad file (decision 9). Reason: a later
  field that removes access (for example `revoked`) must never be ignored by an old reader.
  A later writer that adds such a field writes `version = 2`.
- 1.0 accepts exactly one `[[credential]]` with `kind = "owner"`. Zero or more than one is a
  bad file in 1.0. (The access model lifts this with `version = 2`.)
- Unknown keys in a `[[credential]]` are a bad file (`deny_unknown_fields`), for the same reason.
- `secret` follows the `web.token` rule. `name` is `[a-z0-9-]{1,32}`. `created` is RFC 3339 UTC.
- The owner of the file is root (user id 0). Any other owner is a bad file (decision 9), also the
  service user: the owner of a file can change the token. The reader does not check the group.
  `linkwatch check` and `web token` give the fix `sudo chown root:linkwatch <file>`. For a mode that
  is too wide they give `sudo chmod 0640 <file>`. For other bad files they advise `--new`. The
  `--new` question over a wrong owner or mode names that cause and its repair command.

The cookie keeps the name and the attributes of 0439: `linkwatch_token`, 90 days, `HttpOnly`,
`SameSite=Lax`, host-only (no `Domain`). Its value is now the own key of the browser, not the
owner token ([home-mode.md](home-mode.md) §4).

## 4. Install and upgrade behaviour

dpkg replaces an **unmodified** conffile on upgrade. A person on 0.x with the old unmodified
`linkwatch.toml` gets the new file without `listen`. Without a token file, the default stays
`127.0.0.1:8080` (decision 7), so the upgrade does not open the UI to the network.

| Case | Token file after | Listen after |
|---|---|---|
| First install | made | `0.0.0.0:8080` |
| Upgrade, config with explicit `listen` (any value) | unchanged | unchanged |
| Upgrade from 0.x, unmodified config | not made | `127.0.0.1:8080` (as before) |
| Upgrade from 0.x, `[web] token` in config, no `listen` | not made | `127.0.0.1:8080` (as before) |
| Upgrade from 1.0+, file exists | unchanged | unchanged |
| Remove, then install again (conffiles stay, `$2` set) | unchanged | unchanged |
| Purge | deleted | – |
| 0.x person runs `sudo linkwatch web token --new` | made | `0.0.0.0:8080` if no `listen`; the command says so |
| `deploy/install.sh` (no package) | made if absent | same rule |

The 0.x person keeps the manual way. The new command is the way to the automatic one, and it
prints the listen change before it writes (§5).

## 5. Device command `linkwatch web token`

New CLI subcommand group `web`, first verb `token`. It reads the config (`--config`, default
`/etc/linkwatch/linkwatch.toml` through the unit's path) to know the token source and listen.

`sudo linkwatch web token` prints (English, plain, no colours):

```
Token: <secret>
Open one of these addresses, then paste the token on the sign-in page:
  http://192.0.2.10:8080/      (eth0)
  http://192.0.2.11:8080/      (wlan0)
  http://<hostname>.local:8080/ (works when the device announces mDNS, for example avahi)
Or open the address with the token once: http://192.0.2.10:8080/?token=<secret>
Do not send this token in a chat: whoever has it controls the measurement.
```

- Addresses, from the `link` adapter (netlink, no subprocess): IPv4 addresses of interfaces that
  are up: physical ones first, then those of `[[interfaces]]`, then others such as a bridge. No
  loopback, container or VPN interface, unless `[[interfaces]]` names it. With `listen` on one address: only that address.
  No such address: "No home network IPv4 address found", and that VPN and container addresses are
  not listed. With `listen` on loopback: one line that says the UI is local only and how to change it.
- Config token in use: print the config token and the line "this token comes from the config
  file; `--new` does not change it". `--new` exits with code 1 and the same line.
- No read permission: exit 1, "run with sudo (the token file is readable by root and the
  linkwatch group)". It never prints a partial file.
- `--new`: writes a new file atomically (temporary file in `/etc/linkwatch`, mode 0640,
  `fchown` to `root:linkwatch`, `fsync`, `rename`). Then prints as above, plus "every device
  that signed in with the old token must sign in again". The service reads the file within 2 s.
- `--new` when the file does not exist and `listen` is absent: before it writes, it prints
  "the UI will listen on the home network (0.0.0.0:8080)" and asks for `yes` unless `--yes`.
- `--new` when the file exists but is not a valid v1 file (for example a later `version = 2`
  after a downgrade): print that the file holds credentials this version cannot read and ask
  for `yes` unless `--yes` (access-model.md §3).
- The command asks the running service before it names an address, with and without `--new`.
  For `0.0.0.0` it asks the first up LAN address. The token file only says where the next start
  listens. When only `127.0.0.1` answers, it prints the restart command and "After the restart,
  open ...". When the address does not answer within 1 s, it prints "unknown" and no address.
  When nothing listens, it prints the text of the other `web` commands (`src/cli/web_down.rs`, task 0830).
- `--qr`: also shows a QR code of the sign-in address with the token, for a phone camera (task 0444).
- `--quiet`: prints nothing on success (the package install uses it with `--new`). Errors still go to stderr.
- No `--json` in 1.0 (no consumer yet).

The sign-in page (0439 `TOKEN_COMMAND`) changes from `sudo grep token ...` to
`sudo linkwatch web token`, in English and Ukrainian.

## 6. Cost: plain HTTP

The UI is plain HTTP on the home network. Another device on the same network can capture the
token (in the URL or in the form, once per browser) or the key of a browser (in every cookie, task 0566) when it can see the traffic: a shared Wi-Fi
without client isolation, an ARP spoofer, a hacked smart device. With either it can control
the measurement (start or stop a session) and read everything the UI shows (addresses, Wi-Fi
names, neighbour networks). It cannot run commands on the device. Limits that stay:

- The token is never in logs: `Referrer-Policy: same-origin` (no `Referer` to another origin; 0475), the redirect drops `?token=`
  (0439), the postinst does not print it.
- A changed token (`--new`) stops every captured copy and every key within 2 s. `web revoke <name>` stops one key.
- HTTPS needs a certificate that phones trust and a domain name. That is not in 1.0
  (access-model.md §8).
- Wrong-token limit (task 0493): after 10 wrong tokens in one minute, a source address gets
  `429` until its minute ends (max 60 s). In that time each request of that address that gives an
  owner token gets `429`, also with the right token: a Bearer header or `?token=` on any path, an old or wrong cookie on
  any path but the public GETs below, and the sign-in form POST. The key of a browser in the cookie goes on: it
  has 130 random bits, so no guess finds it (task 0596). A browser with a view-only key waits when the request also
  gives a Bearer or `?token=`. The `web` commands go on: they connect from a random address of
  127.0.0.0/8. With `listen` on one IPv6 address there is no such address, so they wait too. The sign-in page, its style and
  script, the pairing status and the pairing end still load with a cookie or with no token (review
  0494 r1 f2). Devices behind one source address (a reverse proxy, a NAT port forward, a VPN
  gateway) share one count, so one of them can make the others wait. IPv6 counts per full address, not per /64;
  the connection share (32 of the 64 web connections, `PEER_V6_PREFIX`) counts per /64, unlike
  this count. When 256 addresses wait, a new address
  with a wrong token waits too; a right token from a new address is never slowed. A peer with many
  addresses (one IPv6 device can take many of its /64) is not bounded: with 9 wrong tokens per
  address no address waits. The defence against a guess is the token length (a made token has
  130 random bits), not this limit. A cookie does not count on a GET of the sign-in page, its
  style and script, the pairing status and the pairing end, nor on the sign-in form POST (task
  0494): a browser with a stale cookie always gets the sign-in form. A wrong token in the URL or
  the `Authorization` header counts on every path, also beside a view-only key.
- Beside a key with full access (`full`, or `host` on the measuring computer), a token in the URL or the header is
  not compared and not counted, and the key goes on (task 0603). So the answer does not tell if that token is right,
  and a proxy that adds its own `Authorization: Bearer` does not lock its browsers out. Such a request has the rights
  of the key only, also with the right Bearer. The commands send no cookie, so they keep the host right. A
  page still drops `?token=` from its URL. All cases: the table in `crates/lw-web/src/token_guard.rs`.
- One request tests one owner token at most (task 0568), because the limit counts requests: the one value of
  `Authorization: Bearer` or `?token=`, else the only cookie, and only where a cookie counts. Two different values in the URL and
  the header are wrong together; the same value again is one value. The look at the limit and the count are one step, so
  parallel requests get no more than 10 tries (task 0603). `POST /signin` compares only the value of its form, and looks at the limit again when the form came.

This text goes to `docs/INSTALL.md` (web section) and to `docs/LIMITS.md`.

## 7. User scenarios

Mark: **[code]** = checked in the code on 2026-12-08 (file named), **[spec]** = this spec makes
it, **[not checked]** = not verified.

1. **First sign-in from a computer.**
   1. `sudo apt install ./linkwatch_*.deb`. The postinst makes the token file [spec].
   2. Run `sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check`, then
      `sudo systemctl start linkwatch`. The first install does not start the service
      [code: `packaging/deb/postinst`].
   3. Run `sudo linkwatch web token`. It prints the token and the addresses [spec].
   4. Open `http://<address>:8080/` in the browser. The sign-in page opens [code: 0439 `access.rs`].
   5. Paste the token. The server sets the cookie for 90 days and opens the UI [code: 0439].
   On the device itself, `http://localhost:8080/` also works [code: `host_allowed`].
2. **From a phone.** The same steps 3 to 5 on the phone. The person types the 26 lowercase
   characters from the terminal [spec]. Or the person scans the terminal QR (`web token --qr`, 0444).
   Approval of a new browser by code or QR is built too (0443, [web-pairing.md](web-pairing.md)).
3. **Where the QR appears and what it holds.** `sudo linkwatch web token --qr` shows in the
   terminal a QR of `http://<address>:8080/?token=<secret>` (the permanent owner token, task 0444).
   One-time approval by QR is pairing ([web-pairing.md](web-pairing.md) §2).
4. **How a person finds the address; what when it changes.** The command prints the IPv4
   address per interface and `<hostname>.local` [spec]. Other ways: the router's device list.
   `.local` works only when the device runs an mDNS responder; the package does not depend on
   one [code: `Depends: adduser | passwd` in `packaging/build-deb.sh`]. Phones resolve `.local`
   names on iOS and on recent Android [not checked]. The Host check accepts IPv4 literals,
   names without a dot, and `.local .lan .home.arpa .internal` [code: 0439 `host_allowed`].
   A router DNS name such as `device.router.box` gets 403 [code]; see owner question 3.
   When DHCP gives a new address: the `0.0.0.0` listener answers on it with no restart
   [not checked on the lab; it is normal Linux behaviour]. The old bookmark fails. The cookie is
   host-only [code: `token_cookie` sets no `Domain`], so at the new address the browser has no
   cookie and the sign-in page opens again. Fix: a DHCP reservation in the router, or the
   `.local` name.
5. **Does the UI need the internet?** No. The built UI has no external URL [code: grep of
   `src/web/ui/dist` finds only the SVG namespace string]. The CSP is `default-src 'self'`
   [code: `APP_CSP`], so the browser loads nothing from outside. The sign-in page and its style
   are served by the device [code: `signin.css`]. The token check is local. So the UI works in
   the home network during an internet outage [not checked end to end on a phone].
6. **Several networks (Ethernet, Wi-Fi, VPN).** One listen address [code: `TcpListener::bind`
   with one `SocketAddr`, `lw-web/src/lib.rs`]. `0.0.0.0` means every IPv4 address of the
   device: Ethernet, Wi-Fi, a VPN tunnel, container bridges. If the device joins a guest or
   public Wi-Fi, the sign-in page is reachable there too; data and control still need the token
   [code: 0439 `guard`]. To limit it, set `listen` to one address; while that address
   does not exist on the device, the web part does not listen and tries again, at most 60 s apart
   [code: `src/cli/wire/port.rs`, task 0846]. Per-interface
   listen is after 1.0 (access-model.md §7). A VPN on the measuring device is already a
   readiness risk (`vpn_active`) [code: `risks.rs`].
7. **The network name or the address changes during a measurement.** The token and the
   cookie do not depend on the Wi-Fi name [code: the cookie holds only the secret]. A new
   Wi-Fi name with the same address: nothing changes. A new address: the open page loses its
   connection; the person opens the new address and signs in again (point 4). The measurement
   session continues; the web listener is not restarted [not checked on the lab].

## 8. Tests (behaviour, lowest layer)

`lw-config` (pure, table tests in `config/tests.rs` or a new `credentials_tests.rs`):

- v1 file parses; `version = 2`, two credentials, unknown key, short secret, bad name: each is
  a bad file with a message that names the key.
- Token source priority: config token > file > none.
- Listen resolution table: (listen set / absent) × (source config / file / none) → address.
  The table of §4 rows 1 to 4 must be rows of this test.
- Generated secret: 26 chars of `a-z2-7`, two calls differ.

`lw-web` (extend `signin_tests.rs` / `tests.rs`):

- File token replaced on disk: the old cookie gets the "saved token no longer works" page,
  the new token signs in, without a server restart (use a recheck interval of 0 in tests).
- Bad file after a good one: the old token keeps working; a warning is logged once.
- Bad file at start: sign-in page, control off, no 200 on `/api/status`.
- The sign-in page shows `sudo linkwatch web token`, never `grep`.

CLI (`src/cli/web_token.rs`, file I/O through a temp directory, no netlink in tests):

- Show with the config token: prints the config line; `--new` exits 1, the file is unchanged.
- `--new` writes mode 0640 and a parseable v1 file; an old file is replaced in one `rename`.
- No permission: exit 1, the output has no part of the secret.
- `--new` over a `version = 2` file without `--yes` and without `yes`: exit 1, the file is unchanged.

Packaging (`packaging/check-deb.sh` and a postinst shell test):

- The token file is not in the `.deb` and not a conffile.
- postinst `configure` with `$2` empty makes the file 0640 `root:linkwatch`; a second run
  keeps the same secret; with `$2` set it makes nothing; no run prints the secret.
- postrm `purge` deletes the file.

## 9. Files and rounds of the code step

Round 1 (one worker, Sonnet): config and service side.
- `crates/lw-config/src/credentials.rs` (new: format, parse, generate, atomic write),
  `config.rs` (`listen: Option<SocketAddr>`, `Web::resolve`), `config/validate.rs`, tests,
  `Cargo.toml` (`getrandom`).
- `crates/lw-web/src/access.rs`, `lib.rs` (token holder that rechecks the file), `signin.rs`
  (command text EN, UK), tests. `src/cli/wire.rs`.
- `crates/lw-check` (`FAIL` line for a bad token file).

Round 2 (one worker, Sonnet): command and packaging.
- `src/main.rs` (subcommand `web token`), `src/cli/web_token.rs` (new).
- `packaging/deb/postinst`, `postrm`, `packaging/linkwatch.toml`, `packaging/check-deb.sh`,
  `deploy/install.sh`, `examples/linkwatch.toml`.
- `docs/INSTALL.md`, `docs/LIMITS.md`, `CHANGELOG.md` (Unreleased), the ADR (decision:
  automatic token and LAN listen by default).

Hit every surface: CLI yes (new command), web yes (sign-in text, token reload), live monitor
no, verdicts no, strings yes (sign-in EN and UK), API types no, features: `--no-default-features`
must pass, docs yes. How to check: full CI on the CI host; a manual install on a lab-like VM
(first install, upgrade from the last 0.x `.deb`, purge) with the §4 table as the checklist.

## 10. Owner questions

1. Terminal QR in 1.0 (`sudo linkwatch web token --qr`)? Recommended: yes. Reason: 0440 exists
   for the phone, and typing 26 characters is the weak step. Cost: one pure-Rust QR crate
   (size and licence not checked yet). The QR holds the permanent owner token.
2. A 0.x person upgrades: should the upgrade make the token file but keep loopback?
   Recommended: no (as specified). Reason: a file that nothing uses confuses `web token`
   output; the person runs `--new` when they want it.
3. Router DNS names (for example `*.box`, `*.home`) get 403 from the Host check.
   Recommended: add `[web] hosts = [...]` allow list after 1.0, not now. Reason: IPv4 and
   `.local` cover the 1.0 scenarios; a wider rule weakens the DNS-rebinding defence.
