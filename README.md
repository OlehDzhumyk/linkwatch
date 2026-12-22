# linkwatch

**Is it my device, my router, or the internet? linkwatch records where your home connection failed, when, and for how long.**

<img src="docs/images/now-wifi-problem.png" width="720" alt="The Now view of linkwatch: the verdict Wi-Fi problem, the path from the monitor to the internet, the last hour and three incidents with start time and duration">

*The Now view with synthetic demo data, from the development version. The newest release can look different.*

## Install in 3 steps

You need a Linux computer with systemd that stays at home: a Raspberry Pi (64-bit OS), a mini PC, or a laptop on mains power. It measures its own connection, not your phone.

1. **Download.** Find your CPU type with `dpkg --print-architecture`. Set `V` to the newest version on [Releases](https://github.com/OlehDzhumyk/linkwatch/releases) (a version with a suffix such as `-rc.1` is a release candidate) and run:
   ```sh
   dpkg --print-architecture     # amd64 or arm64; another value: see docs/INSTALL.md §2
   V=1.1.1
   wget https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/linkwatch_${V}_$(dpkg --print-architecture).deb
   wget https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/SHA256SUMS.txt && sha256sum -c --ignore-missing SHA256SUMS.txt
   ```
2. **Install:** `sudo dpkg -i linkwatch_${V}_$(dpkg --print-architecture).deb`
3. **Check, then start.** Correct each `FAIL` line of the check before you start.
   ```sh
   sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check
   sudo systemctl start linkwatch
   ```

Open `http://127.0.0.1:8080/` on that computer. For a headless board, or to use your phone: the package makes a web token on the first install; `sudo linkwatch web token` shows it and the addresses to open (`--qr` for a phone camera): [INSTALL §4](docs/INSTALL.md#4-configure).

An Ethernet cable alone is enough to start, but it says less about the cause. Connect Wi-Fi in your OS, now or later: linkwatch never joins a network. Cable and Wi-Fi together can tell a Wi-Fi fault from a router or line fault.

**New versions:** linkwatch does not check for them. [Follow the releases](docs/INSTALL.md#follow-releases). Full guide: [**docs/INSTALL.md**](docs/INSTALL.md).

---

[![CI](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/ci.yml/badge.svg)](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/ci.yml)
[![Release](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/release.yml/badge.svg)](https://github.com/OlehDzhumyk/linkwatch/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/License-PolyForm%20Shield%201.0.0-blue.svg)](LICENSE.md)
![Linux amd64 / arm64](https://img.shields.io/badge/Platform-Linux%20amd64%20%7C%20arm64-informational)
![Pure Rust](https://img.shields.io/badge/Rust-Pure%20%23!%5Bforbid(unsafe_code)%5D-orange)

**Continuous network path monitor & router security diagnostics for Linux.**  
It compares the layers of each path: **Wi-Fi**, the **router**, the **ISP line**, **DNS**, and the **monitoring host itself**.

`linkwatch` runs continuously on a Raspberry Pi, mini PC, or Linux box next to your router — probing Wi-Fi and wired Ethernet concurrently every second, isolating ISP vs wireless faults, auditing your gateway, and turning raw telemetry into crisp incident reports.

> **Project origin.** This is a personal tool, written with heavy help from AI coding agents ("vibe-coded") to diagnose Wi-Fi drops in a shared flat. It is Rust with no `unsafe` of its own (`#![forbid(unsafe_code)]`) and no external shell calls (`ping`/`iw`/`curl`). Read the code and check it against your own needs before you rely on it.

---

## How it tells causes apart

Every configured interface (`SO_BINDTODEVICE`) is probed across 7 layers simultaneously. Comparing layers and comparing Wi-Fi against Ethernet at the exact same second pinpoints where packets are lost:

| Layer | Target & Method | Failure Means |
|---|---|---|
| **Link** | Kernel state via `sysfs` / `getifaddrs` | Unplugged cable, interface down, Wi-Fi disassociated |
| **Wi-Fi** | `nl80211` netlink stats, airtime survey, beacon IEs | Weak RSSI, congested channel, retries, RSN/WPS posture |
| **Router (GW)** | Unprivileged `SOCK_DGRAM` ICMP + optional UPnP IGD | Local Wi-Fi hop or gateway hang / reboot |
| **ISP hop** | TTL-limited hop discovery (`IP_TTL 2..=4`, `IP_RECVERR`) | Access line / modem / DOCSIS / fibre fault |
| **Internet** | Multiple public IPs (ICMP + TCP `:443`) | Upstream transit outage (only when all fail) |
| **DNS** | Direct UDP A-record query to resolvers | Name resolution only |
| **Speed** | Scheduled plain HTTP/1.1 download tests | Peak congestion / household bufferbloat under load |

| Wi-Fi Path | Cable Path | Verdict |
|---|---|---|
| Fails at router | Healthy | **Wi-Fi problem** |
| Fails | Fails at ISP hop | **ISP line problem** |
| Fails | Fails at router | **Router problem** |
| Works | Works | **All OK** |

---

## Feature Matrix

- **Zero-subprocesses & Rust:** Unprivileged ICMP, TCP connect, DNS queries, `nl80211`, UPnP SOAP, SNMP v1/v2c, TR-064 HTTP Digest, OpenWrt `ubus`, MikroTik REST, and `rustls` HTTPS (crypto: `ring`, the one dependency with C and assembly code) all in memory with explicit timeouts.
- **Observer vs network attribution (`host` stream):** Monitors CPU, RAM, disk, thermal throttling / Raspberry Pi undervoltage, NTP sync, Wi-Fi `power_save`, `ifindex` driver resets, clock jumps, and OS suspend. Observer-caused glitches are tagged `observer` and excluded from ISP outage totals.
- **Privacy-preserving LAN sweep & UPnP telemetry (`host` stream):** Optional active LAN client counts (`[intervals] lan_s >= 60`, counts only — MACs hashed in RAM and never stored) plus UPnP IGD WAN throughput, link rate, and saturation alerts (`[router] enabled = true`).
- **Router Diagnostics & Advisor (`Diagnostics` tab):**
  - Read-only protocol adapters: **`auto`**, **`upnp`**, **`snmp`** (including IF-MIB interface error/discard counters), **`tr064`** (HTTP Digest), **`openwrt`** (`/ubus`), **`mikrotik`** (`/rest/system/*`), and **`http`**.
  - Gateway LAN port risk check (`21/FTP`, `23/Telnet`, `80/HTTP`, `443/HTTPS`, `22/SSH`, `53/DNS`, `49000/TR-064`), RFC1918/loopback SSRF enforcement, and RAM-only credentials.
  - Manual on-demand CVE + CISA KEV lookup (CIRCL + NIST NVD 2.0 + offline `cve-bundle.json[.gz]`, CPE query normalization, firmware version matching, 24 h cache).
  - Rule-based Wi-Fi, security, router, and host recommendations (`/api/advice`) + passive Wi-Fi security IEs (`WPA2`, `WPA3`, `TKIP`, `Open`, `WPS`, `PMF`).
- **4-Tab Web UI with multi-language support (`EN` / `UA`):**
  - **Now:** the current verdict, the path strip, one card per path, the current measurement, speed tests, the last hour and recent incidents, and the **Bad now** button: one press marks a bad moment (`linkwatch mark` does the same on the command line). linkwatch keeps the data around it and says what it saw. A view-only guest cannot mark.
  - **Sessions:** the **Statistics** panel (availability, outages and blame per day, week, month or all kept data, from the daily summaries; today is "in progress" and shows after its UTC day ends), session list, session report and incidents, `15 m`–`72 h` timeline, hourly loss profile, events, comparison of 2–8 sessions, Markdown/JSON export and the support report.
  - **Map:** TOML floor plans (`[site] file`, example `examples/site.toml`) with wall materials, doors, floors above and below, a 5 GHz obstacle estimate, the measurement point switch, the plan and the points table.
  - **Diagnostics:** recommendations, Wi-Fi links, channel spectrum and scan table with RSN/WPS badges, host/UPnP/LAN status, observer and security events, router audit and CVE lookup.
  - Static i18n registry (`src/web/ui/src/i18n.ts`; see [docs/I18N.md](docs/I18N.md)). Strict offline CSP, zero CDNs.
- **Offline CLI Analysis & Alerts:**
  - `linkwatch analyze` (with `--router-log` DOCSIS matching) and `linkwatch compare` (cross-room fingerprint matching & `±2 s` alignment, plus `/api/compare`).
  - Optional `[alerts]` `ntfy` notifications on sustained outages and passive security alerts (`gateway_mac_change`, `rogue_gateway`, `rogue_dhcp`, evil-twin OUI, DNS anomalies).
  - Optional `[alerts] digest = "weekly"` or `"monthly"`: one short ntfy summary of the Statistics numbers. Daily set-up: [INSTALL, Daily use](docs/INSTALL.md#daily-use).
  - Crash-safe append-only JSON Lines storage with gap-free `seq`, torn-tail recovery, background `.jsonl.gz` compression, disk-pressure guards, and `systemd` watchdog integration.

---

## Build and package

To install a release, use the 3 steps at the top. This section is for other CPU types and local changes.

### Build from source (static musl or native release)

```sh
cargo build --release --locked
```

The features `cve` and `alerts` use the crate `ring`, which has C and assembly parts. The build needs a C compiler: `gcc` or `clang` of your system for a native build. A static cross-build to arm64 needs `clang` and `rust-lld`, and no musl or arm64 C library:

```sh
rustup target add aarch64-unknown-linux-musl
export CC_aarch64_unknown_linux_musl=clang
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$(find "$(rustc --print sysroot)" -name rust-lld -type f | head -n1)"
cargo build --release --locked --target aarch64-unknown-linux-musl
```

For a static amd64 build on an amd64 host, set `CC_x86_64_unknown_linux_musl=gcc` and the linker variable of that target. A build with `--no-default-features` needs no C compiler.

Make and install the package from your build:

```sh
packaging/build-deb.sh target/release/linkwatch     # -> target/deb/linkwatch_<version>_<arch>.deb
sudo dpkg -i target/deb/linkwatch_<version>_amd64.deb   # or _arm64.deb
sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check
sudo systemctl start linkwatch
```

#### Cargo features

Three extensions are cargo features. All are in `default`, so a normal build has them.

| Feature | What it adds | Crates |
|---|---|---|
| `router-audit` | Router probes (UPnP, SNMP, TR-064, OpenWrt, MikroTik, HTTP banner) and the gateway port check | `snmp2`, `md-5` |
| `cve` | On-demand CVE / CISA KEV lookup over HTTPS | TLS stack |
| `alerts` | ntfy alerts | TLS stack |

The TLS stack is `rustls`, `ring`, `tokio-rustls` and `webpki-roots`. Only `cve` and `alerts` need it. To build the core alone, run `cargo build --release --locked --no-default-features`. To keep some features, run for example `cargo build --release --locked --no-default-features --features alerts`.

A config file works in every build. In a build without a feature, its section is still read. The web endpoint of that feature answers `404` with "not built with the `…` feature". `linkwatch check` skips the gateway port item, with a note.

To develop the Web UI (Node 20+):

```sh
npm ci --ignore-scripts
npm run check     # strict TypeScript typecheck
npm run build     # emits ES modules to src/web/ui/dist/ (committed)
```

Run the same checks as CI (clippy, tests, bindings, UI) on a Linux host or in Docker:

```sh
scripts/ci.sh             # needs Rust with clippy and Node
scripts/ci.sh --docker    # IMAGE=<image with Rust + Node>
```

For manual service install (without `.deb`):

```sh
cp target/release/linkwatch deploy/
cp examples/linkwatch.toml deploy/linkwatch.toml
sudo deploy/install.sh
sudo systemctl start linkwatch
```

> **Dual-interface routing on one subnet:** Running Wi-Fi and Ethernet in the same LAN subnet requires `arp_ignore=1`, `arp_announce=2`, and loose `rp_filter` (configured by `deploy/90-linkwatch.conf` and verified by `linkwatch check`). These ARP and `rp_filter` values apply to all interfaces of the host. See "Kernel settings" in [docs/INSTALL.md](docs/INSTALL.md) for what they change and how to remove them.

---

## CLI Usage

```sh
linkwatch check [--deep]                               # preflight; --deep adds ~10 s of active self-tests
                                                       # ends with a readiness block: what spoils which conclusion (docs/ADVISOR.md)
linkwatch calibrate --seconds 60                       # idle baseline of every path -> calibration.json (informational; not yet used by analyze/compare)
linkwatch run --point B1/F2/R3                         # start monitoring loop + Web UI
linkwatch sessions                                     # list recorded sessions
linkwatch config [--show-secrets]                      # print the effective configuration as TOML; secrets show as "<hidden>"
linkwatch analyze /var/lib/linkwatch/<id> --router-log docsis.txt > report.md
linkwatch compare /var/lib/linkwatch/<s1> /var/lib/linkwatch/<s2> > compare.md
linkwatch analyze <session> --reclassify               # recompute the path state of every sample with the current classifier
                                                       # (old sessions get classifier fixes; default off). Also: compare, support-report
linkwatch support-report <session> --audience isp --lang uk --format md > ticket.md
                                                       # redacted pack for isp | landlord | admin; en | uk; text | md | html | json
```

Every command accepts `--config <file>` (or `LINKWATCH_CONFIG`) and `--data-dir <dir>` (overrides `data_dir` of the config).

Default Web UI: on the home network (`0.0.0.0:8080`) when the token comes from the token file that the first install makes, else `http://127.0.0.1:8080/`; an explicit `[web] listen` wins. `sudo linkwatch web token` shows the token and the addresses; `--new` replaces it (the service uses it within 2 s). Without the token the UI shows a sign-in page that names that command. With a token, `[web] view = "open"` lets anyone on the network read the UI; changes still need the token.

---

## Session Data Layout

`<data_dir>/<session>/`:

```text
meta.json                 session ID, start time, host/host_id, point, fingerprint, full config
samples-YYYYMMDD.jsonl    per-second interface probes & path state
events-YYYYMMDD.jsonl     state/verdict changes, roaming, disconnects, security alerts, heartbeats
wifi-YYYYMMDD.jsonl       station telemetry, channel survey, scans (with security/WPS/PMF IEs)
speed-YYYYMMDD.jsonl      periodic download speed tests
host-YYYYMMDD.jsonl       observer health, UPnP router telemetry, LAN device counts
heartbeat                 atomic crash-recovery timestamp
summary.json              clean shutdown summary
```

Old daily files compress automatically to `.jsonl.gz`.

---

## Documentation

- [**Install and first measurement**](docs/INSTALL.md) — step-by-step guide for a new user.
- [**Features**](docs/FEATURES.md) — reference for probing, router adapters, advisor rules, CVE engine, site geometry and every API endpoint.
- [**Architecture**](docs/ARCHITECTURE.md), [**Module contracts**](docs/CONTRACTS.md) and [**Decisions**](docs/adr/) — structure, internal Rust boundaries and invariants.
- [**Roadmap**](docs/ROADMAP.md) — planned work.
- [**Adding a UI language**](docs/I18N.md) — 4 steps.
- [**Failure scenarios**](docs/FAILURE-SCENARIOS.md), [**Host isolation scenarios**](docs/HOST-ISOLATION-SCENARIOS.md) and [**Diagnostics methods**](docs/DIAGNOSTICS-METHODS.md) — edge cases and measurement methods.
- [**Incident attribution**](docs/INCIDENT-ATTRIBUTION.md), [**Advisor**](docs/ADVISOR.md) and [**Support report**](docs/SUPPORT-REPORT-DESIGN.md) — how conclusions are made and shared.
- [**UI design**](docs/UI-DESIGN.md) and [**Deployment scenarios**](docs/DEPLOYMENT-SCENARIOS.md) — design references.
- [**Changelog**](CHANGELOG.md) — release history.

See [examples/linkwatch.toml](examples/linkwatch.toml) and [examples/site.toml](examples/site.toml) for fully commented configuration templates.

---

## License

**[PolyForm Shield 1.0.0](LICENSE.md)** (`Required Notice: Copyright (c) 2026 OlehDzhumyk`). Free to use, modify, and share for personal or internal business purposes (preserving notice), excluding competing products or services. Source-available (not OSI open-source).
