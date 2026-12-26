# Linkwatch Deployment, Discovery & Onboarding Scenarios

> **Not a user document.** This page holds design ideas for developers. To install linkwatch, read [INSTALL.md](INSTALL.md).
>
> Only section 1 describes what exists. Sections 2 to 4 are proposals: `linkwatch doctor`, `linkwatch status`, `linkwatch bundle`, `--port-auto`, `--keep-awake`, `web.allowed_hosts`, `runtime.json`, the mDNS name and the `#token=` link do not exist, unless a line says "Built" or "Built in part".

The scenarios `D1`–`D11` show where installation, discovery and access can fail in a real home.

---

## 1. Current Baseline & Root Pain Points

What happens today:
1. `linkwatch run` records the session and serves the web UI. `[web] enabled = false` or `--no-web` turns the UI off.
2. The first install of the package makes a web token; `sudo linkwatch web token --new` makes a new one. With this token file and no `[web] listen`, the UI answers on the home network (`0.0.0.0:8080`), else only on the computer (`127.0.0.1:8080`).
3. How a browser gets access (token, QR code, code of a new device, view-only access): [INSTALL.md](INSTALL.md#open-the-web-ui). Limits: [LIMITS.md](LIMITS.md#access-to-the-web-ui). Scripts send `Authorization: Bearer <token>`.
4. A request without a token passes only with an allowed `Host` header: an IPv4 or bracketed IPv6 address, `localhost`, a name without a dot, or a name that ends in `.local`, `.lan`, `.home.arpa` or `.internal`. Others get `403`. A request with the correct token has no `Host` check.
5. A busy port logs one error and the monitor runs without the UI. The service tries the port again, at most 60 s apart. `linkwatch check` and the `web` commands name the busy port. A firewall rule, Docker `bridge` isolation or sleep of the laptop gives only an error of the browser.
6. Live data comes from the Server-Sent Events stream `GET /api/live`.
7. To compare two computers, you copy the folder `<data_dir>/<session>` by hand (for example with `scp`), then run `linkwatch compare`.

Design goals:
- **Zero-guesswork startup:** Never silently collide on `8080`; print an actionable banner (URL, QR code in TTY, mDNS name, firewall hint) and persist the runtime endpoint in a state file.
- **No manual token typing on phones:** QR pairing with `#token=` hash-fragment auto-consumption + short-lived bootstrap or read-only share tokens where appropriate.
- **Preflight diagnostics (`linkwatch doctor`):** Check capabilities, Wi-Fi power save, firewall, port availability, clock sync, and container network mode *before* a 24-hour soak fails.
- **Safe remote & multi-probe ergonomics:** Explicit proxy/Tailscale host allowlist, SSE unbuffering, and clean session bundle export/pull.

---

## 2. Target Architecture Building Blocks

### 2.1 Port & Bind Strategy
- **Dedicated default port:** Prefer an unregistered high port (e.g. `17840` or `8742`) over `8080` (heavily contested by proxies, dev servers, Torrent WebUIs, and Syncthing/Arr stacks), while still honoring `--port` / `web.port`.
- **Automatic fallback (opt-in / interactive):** When configured port is busy (`EADDRINUSE`), fail cleanly in systemd/daemon mode with the owning process name if inspectable, or optionally bind the next free port (`port + 1..port + 10`) when `--port-auto` is set, writing the bound address to `<data_dir>/runtime.json` (`pid`, `urls`, `mdns`, `started_at`).
- **Bind scope clarity:** Distinguish `127.0.0.1` (local-only, no LAN access), `<lan-ip>` / `0.0.0.0` (LAN UI), and explicit allowed `Host` headers (`web.allowed_hosts`) for reverse proxies / `.local` / Tailscale MagicDNS.

### 2.2 LAN Discovery (mDNS / DNS-SD)
- Advertise `_http._tcp` (and/or `_linkwatch._tcp`) with hostname `<host>.local` or `linkwatch-<short-id>.local` including TXT records (`ver`, `mode=lan|ro`, `path=/`).
- **Fallback always required:** mDNS fails on Android (older OS / OEM ROMs), corporate VPNs, VLAN splits, and routers with Client/AP Isolation enabled. Every mDNS announcement must remain secondary to direct LAN IP + QR + explicit static URL.

### 2.3 QR Pairing & Authentication Flow
- Built (task 0440): `sudo linkwatch web token --qr` prints a UTF-8 (or ASCII) terminal QR code of `http://<lan-ip>:<port>/?token=<token>`; the server moves the token into a cookie and drops it from the URL. Not built: a QR on startup and the `#token=` form below.
- **Why `#token=` instead of `?token=`:** URL fragments stay client-side; they are not written to HTTP proxy access logs or `Referer` headers. The Web UI reads `location.hash`, stores the token in `localStorage`/`sessionStorage`, and immediately calls `history.replaceState` to strip the fragment from the address bar.
- **Two levels of access:** Built ([ADR 0017](adr/0017-guest-credentials-in-a-service-written-file.md), [ADR 0021](adr/0021-own-key-for-each-browser-full-access-only-on-the-host.md)). Each browser has its own key.
  - Full access: reads all and controls the measurement. Only the measuring computer gives it, to one browser or, with the home mode, to the home network ([home-mode.md](design/home-mode.md)).
  - View only: reads, and every request that changes something gets `403`. The owner revokes one device alone.

### 2.4 Preflight (`linkwatch doctor`)
Before multi-hour captures or daemon setup, check:
1. Port bindability + firewall hints (`ufw status`, `firewalld`, macOS PF/ALF).
2. Container network isolation check (`/.dockerenv` or `/proc/1/cgroup` with non-host netns -> warn that Wi-Fi `nl80211`, ARP, and UPnP/SSDP discovery require `--network=host`).
3. Power / sleep inhibition availability (`systemd-inhibit` / `caffeinate`) and Wi-Fi power-save state (`iw dev <iface> get power_save`).
4. Time sync (`timedatectl` / NTP active) so multi-probe `compare` alignment is trustworthy.
5. `CAP_NET_RAW` / `CAP_NET_ADMIN` or ICMP ping `ping_group_range` permissions.

---

## 3. Branching Deployment Scenarios (`D1`–`D11`)

Each scenario defines **Trigger**, **Branching Outcomes**, **Observed Signals**, and **Recommended Behavior**.

### D1. Port Conflict on Startup (`EADDRINUSE`)
- **Trigger:** Host already runs another service on the configured Web UI port (especially `:8080`).
- **Branches:**
  - *D1a (Daemon / systemd unit):* Built in another way: the measurement is more important than the UI, so the service does not exit. It logs one error with the address and records without the UI (FAILURE-SCENARIOS E3). It tries the port again while it runs (task 0846). `linkwatch check` and the `web` commands name the busy port.
  - *D1b (Interactive CLI / ad-hoc probe with `--port-auto`):* Scan `+1..+16`, bind first free port, write `runtime.json`, re-advertise via mDNS TXT/port, and print the actual URL + QR.
  - *D1c (Stale linkwatch instance still bound):* Detect our own `runtime.json` PID before starting; offer/report "linkwatch already running at `<url>`" instead of failing generically.

### D2. Dynamic DHCP IP Drift on Headless Probe
- **Trigger:** Headless mini-PC/SBC reboots or router lease expires; LAN IP changes (`192.168.0.x -> 192.168.0.y`), breaking saved phone bookmarks.
- **Branches:**
  - *D2a (Home router supports mDNS across LAN):* `http://linkwatch.local:<port>/` resolves seamlessly despite IP change. Built in part: `host_allowed()` accepts each `.local` name; linkwatch announces no name itself.
  - *D2b (Phone/OS ignores mDNS or IPv6 link-local chosen first):* Operator runs `linkwatch status` over SSH or checks DHCP lease; `status` prints current clickable LAN URLs + regenerated QR.
  - *D2c (Dual-homed Ethernet + Wi-Fi probe):* Probe has two LAN IPs; advertise/prefer the primary wired management IP in QR/banner rather than the temporary Wi-Fi test interface IP.

### D3. Phone Cannot Reach Probe on Same SSID
- **Trigger:** Local `curl http://127.0.0.1:<port>` works on the probe, but the phone browser times out (`ERR_CONNECTION_TIMED_OUT`).
- **Branches:**
  - *D3a (Host firewall blocks inbound TCP):* `ufw` / `firewalld` drops packets silently. *Signal:* packets never reach linkwatch HTTP handler. *Fix:* `linkwatch doctor` detects active firewall without rule for configured port and prints exact allow command (`sudo ufw allow <port>/tcp`). Today only [INSTALL.md](INSTALL.md) has the command, for `firewalld`.
  - *D3b (Bound to `127.0.0.1` instead of LAN IP / `0.0.0.0`):* Listening socket only bound loopback. *Fix:* startup banner prominently labels `LOCAL ONLY` vs `LAN ACCESSIBLE`.
  - *D3c (Router AP / Client Isolation or Guest VLAN):* Wi-Fi isolates wireless stations from wired/other wireless hosts. *Signal:* probe cannot ARP/ping phone IP even on same subnet. *Fix:* surface diagnostic hint; suggest wired Ethernet subnet or temporary hotspot / reverse SSH / Tailscale.
  - *D3d (Phone active VPN without LAN bypass):* Corporate/commercial VPN tunnels RFC1918 traffic away from local router. *Fix:* documented troubleshooting note on Web UI / CLI connect sheet.

### D4. Friction & Risk During Token Onboarding on Mobile
- **Trigger:** First-time connection from a phone or tablet without SSH access.
- **Branches:**
  - *D4a (QR code scan with `#token=`):* Camera opens URL, Web UI consumes fragment via `history.replaceState`, persists token, connects SSE cleanly. Not built: today the QR code has `?token=`, and the server moves it into a cookie. A phone can also sign in with a code that the owner approves, with no token on the phone.
  - *D4b (LAN has no HTTPS, browser treats IP origin as insecure context):* Clipboard API (`navigator.clipboard.writeText`) or WebCrypto/Notifications behave differently on `http://<lan-ip>`. *Built:* UI always provides a fallback selectable `<textarea>` / dialog when `navigator.clipboard` rejects in non-secure HTTP contexts (note: `127.0.0.1` / `localhost` is exempt, LAN IP is not).
  - *D4c (User scans QR on shared/guest device):* Full access lets the guest start a new measurement, send a router probe and let other devices in for viewing. *Built in part:* a device that signs in with a code gets view-only access when the owner chooses it, and `sudo linkwatch web revoke <name>` ends it. The QR code of `web token --qr` still gives full access: do not show it to a guest.

### D5. Reverse Proxy, Custom Hostname, or Tailscale Access
- **Trigger:** Operator puts linkwatch behind `caddy`, `nginx`, or `tailscale serve` for HTTPS or remote apartment monitoring.
- **Branches:**
  - *D5a (`Host` header rejected by DNS-rebinding guard):* a request without a token has `Host: monitor.example.com` or `node.tailnet.ts.net`, and `host_allowed()` returns `403` (`.home.arpa`, `.local`, `.lan`, `.internal` already pass). *Fix:* configurable `web.allowed_hosts` plus automatic recognition of `.local` / Tailscale hosts when explicitly enabled.
  - *D5b (Proxy buffers Server-Sent Events):* `/api/live` appears frozen for 30–60s then bursts or drops. *Fix:* always send `X-Accel-Buffering: no`, `Cache-Control: no-cache`, and document proxy websocket/SSE timeouts. Built in part: `Cache-Control: no-cache`; the page marks data older than 60 s as stale.
  - *D5c (TLS terminated upstream while backend checks origin/CSRF):* Keep `Origin` checks compatible with `X-Forwarded-Proto` + configured external origin.

### D6. Docker Container Deployment (`bridge` vs `host`)
- **Trigger:** User installs via Docker to avoid host dependency setup.
- **Branches:**
  - *D6a (Default `bridge` network `-p 8080:8080`):* Container sees only virtual `eth0` (`172.17.0.x`). *Failure:* Wi-Fi `nl80211` scan returns nothing, router gateway looks like `172.17.0.1`, UPnP/SSDP multicast does not traverse bridge, and `127.0.0.1` bind inside container is unreachable even with `-p`.
  - *D6b (`--network=host --cap-add=NET_ADMIN --cap-add=NET_RAW`):* Full visibility of host Wi-Fi, Ethernet, ARP, and UPnP.
  - *Mitigation:* Startup detects virtual container bridge gateway + missing `nl80211` and emits a clear warning banner instead of misleadingly blaming the user's ISP/router.

### D7. Roaming Laptop Probe Enters Sleep or Wi-Fi Power-Save
- **Trigger:** Operator runs a 4-hour capture on a portable laptop, closes the lid or leaves it on battery.
- **Branches:**
  - *D7a (OS suspends host):* Sampling pauses for minutes/hours; wake causes burst of stale socket errors and NTP jump. *Signal:* `clock_jumps` + `gaps` in `SessionView`. *Built in part:* a sleep is a `suspend_gap` event and a gap of the monitor, never an outage. *Fix:* invoke `systemd-inhibit --what=sleep:idle` / `caffeinate -dims` under an opt-in flag (`--keep-awake`).
  - *D7b (NIC enters aggressive power-save on battery):* Gateway ping jitter jumps `2ms -> 150ms` periodically while idle. *Built:* `linkwatch check` warns when the Wi-Fi power save is on.

### D8. Two-Node Lab Collection (`anchor` + `roaming laptop`)
- **Trigger:** Stationary Ethernet node runs continuously while a Wi-Fi laptop moves across rooms (`K`, `R1..R6`, `H`), followed by `compare` and `support-report`.
- **Branches:**
  - *D8a (Unaligned wall clocks):* Roaming laptop clock drifts 8s ahead of anchor; simultaneous drops fail correlation inside `compare` default tolerance. *Built in part:* the session records `clock_synced`, and the support pack warns about a clock that is not synchronized or not known.
  - *D8b (Manual `scp` version/path mistakes):* Copying wrong subdirectory or overwriting live session. *Fix:* HTTP `GET /api/sessions/<id>/bundle.tar.gz` (or CLI `linkwatch bundle pull <url> <session>`) fetches validated immutable/snapshot bundles cleanly.
  - *D8c (Missing point/room metadata):* Operator forgets which session was run in which room. *Built:* `linkwatch run --point <id>`, and the web UI starts a session with a point, label and note. They are in `meta.json`.

### D9. Sharing Findings with Untrusted / External Stakeholders (Landlord, ISP, Support Forum)
- **Trigger:** Operator sends evidence outside the household (`Support`, landlord, neighbor, GitHub issue).
- **Branches:**
  - *D9a (Raw Web UI screenshot or unfiltered `scp` folder):* Leaks LAN topology, device MACs, hostnames, SSIDs, or tokens.
  - *D9b (`support-report` redaction pipeline):* Built. `standard` (the default for `admin`) hides the device half of MAC addresses, paths and tokens; it keeps Wi-Fi names and IP addresses. `strict` (the default for `isp` and `landlord`) hides these too, with the host name and the point labels. `strict` does not hide a building or room name of the site plan in a note or in a router log line (task 0875): read the file before you send it. Both keep the times and the numbers.

### D10. In-Place Upgrade & Config Schema Evolution
- **Trigger:** User upgrades binary/`.deb` on a running probe after schema or Web UI changes.
- **Branches:**
  - *D10a (Stale browser tab caches old ES module with new API response):* Browser fails or renders old layout. *Built in part:* static files have `Cache-Control: no-cache`, so a reload gets the new files. Not built: a page that stays open keeps the old code and does not say so (FAILURE-SCENARIOS F11).
  - *D10b (Old `linkwatch.toml` lacks newly introduced optional fields):* Built: each field has a default. A test keeps every key and value of the 1.0 list readable (`testdata/compat/config-keys.txt`).
  - *D10c (Downgrade, or a config of a newer version):* The older version refuses an unknown key and does not start (FAILURE-SCENARIOS E7). *Fix:* steps for a downgrade in INSTALL.md.

### D11. Data Folder Copied or Restored With the Wrong Owner
- **Trigger:** The operator copies `/var/lib/linkwatch` to a new computer or restores a backup as root.
- **Branches:**
  - *D11a (`.lock` or the data folder is closed to the service):* The service does not start and the error names the file.
  - *D11b (Only a session folder or a day file is closed):* The service runs and stores nothing for these files (FAILURE-SCENARIOS D16). *Fix:* `linkwatch check` tries a write as the service user, and the UI says that nothing is stored.
  - *D11c (The copy stopped in the middle of a `.gz`):* The report can have a clean headline with a part of the data missing (FAILURE-SCENARIOS D9). *Fix:* the headline names the unread part.

---

## 4. Phased Implementation Backlog (Prioritized)

| Priority | Item | Addresses Scenarios |
|---|---|---|
| **P0** | Keep the Web UI HTTP-context clipboard fallback (`textarea` select, built); add `#token=` fragment pairing (not built: today `?token=` then a cookie) | D4a, D4b |
| **P0** | Headline that names unread data; a warning when nothing is stored | D11b, D11c |
| **P1** | An open page that says that a newer version runs; steps for a downgrade | D10a, D10c |
| **P1** | Non-conflicting default port (e.g. `17840`) + owning-PID error + `<data_dir>/runtime.json` | D1a, D1c |
| **P1** | `linkwatch doctor` preflight (Docker netns check, firewall rules); `linkwatch check` has the clock, power save and permissions | D3a, D6 |
| **P1** | Startup TTY QR code (`#token=`) + multi-interface URL banner (`LOCAL` vs `LAN`) | D2b, D2c, D4a |
| **P2** | Built-in mDNS/DNS-SD announcer (`_linkwatch._tcp` / `.local`) + `web.allowed_hosts` proxy config | D2a, D5a, D5b |
| **P2** | `GET /api/sessions/<id>/bundle` + `linkwatch bundle pull` for zero-`scp` multi-probe workflows | D8b |
| **P3** | `--keep-awake` sleep inhibitor | D7a |
