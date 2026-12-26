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

Open `http://127.0.0.1:8080/` on that computer. The page asks for the web token: `sudo linkwatch web token` shows it, and the addresses for a phone or another computer (`--qr` for a phone camera). Then: [read the result, share the report, remove](docs/INSTALL.md#7-read-the-result).

An Ethernet cable alone is enough to start, but it says less about the cause. Connect Wi-Fi in your OS, now or later: linkwatch never joins a network. Cable and Wi-Fi together can tell a Wi-Fi fault from a router or line fault.

**New versions:** linkwatch does not check for them. [Follow the releases](docs/INSTALL.md#follow-releases). Full guide: [**docs/INSTALL.md**](docs/INSTALL.md).

---

[![CI](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/ci.yml/badge.svg)](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/ci.yml)
[![Release](https://github.com/OlehDzhumyk/linkwatch/actions/workflows/release.yml/badge.svg)](https://github.com/OlehDzhumyk/linkwatch/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/License-PolyForm%20Shield%201.0.0-blue.svg)](LICENSE.md)
![Linux amd64 / arm64](https://img.shields.io/badge/Platform-Linux%20amd64%20%7C%20arm64-informational)

linkwatch probes Wi-Fi and Ethernet at the same second and compares the layers of each path: the link, the **router**, the **ISP line**, the internet and **DNS**. It also watches the **measuring computer itself**, so that its own faults do not count as network faults.

**This page describes the next release.** The newest release is 1.1.1. It does not have the parts with the mark *(next release)*; the [changelog](CHANGELOG.md) has the full list.

> **Project origin.** This is a personal tool, written with heavy help from AI coding agents ("vibe-coded") to diagnose Wi-Fi drops in a shared flat. It is Rust with no `unsafe` of its own (`unsafe_code = "forbid"`) and no external shell calls (`ping`/`iw`/`curl`). Read the code and check it against your own needs before you rely on it.

---

## How it tells causes apart

Each measured interface is probed each second. The layer that fails first, and the comparison of Wi-Fi with Ethernet at the same second, tell where the packets are lost:

| Layer | Target and method | A failure means |
|---|---|---|
| **Link** | Kernel state | Unplugged cable, interface down, Wi-Fi disconnected |
| **Wi-Fi** | `nl80211` statistics, channel survey, scans | Weak signal, busy channel, many retries |
| **Router** | Ping | Fault of the local link, or the router hangs or restarts |
| **ISP hop** | Ping of the first router of the ISP, if it answers | Fault of the access line or the modem |
| **Internet** | Several public addresses (ping and TCP `:443`) | Fault beyond the ISP line (only when all fail) |
| **DNS** | UDP query to the resolvers | Fault of name resolution only |
| **Speed** | Download test, every 6 h | Slow line, or delay under load |

| Wi-Fi Path | Cable Path | Verdict |
|---|---|---|
| Fails at router | Healthy | **Wi-Fi problem** |
| Fails | Fails at ISP hop | **ISP line problem** |
| Fails | Fails at router | **Router problem** |
| Works | Works | **All OK** |

---

## What it has

- **Web UI** in English and Ukrainian, with four tabs: **Now**, **Sessions**, **Map** and **Diagnostics**. It loads nothing from the internet.
- **Reports:** a report of one session, a comparison of 2 to 8 sessions, and a support report for the ISP, the landlord or the router admin.
- **"Bad now":** one press, or `sudo linkwatch mark`, marks a bad moment. The report says what linkwatch saw at that time.
- **Statistics:** availability and outages per day, week or month.
- **Pushes** (optional, off by default): outages, security events and a weekly or monthly digest through ntfy.
- **Router check** (optional): read-only queries over UPnP, SNMP, TR-064, OpenWrt, MikroTik or HTTP, and a check of the open ports of the router.
- **CVE lookup** (only when you press the button): a search by the router model in public databases. It is a hint, not a proof: see its limits in [Features §7](docs/FEATURES.md#7-on-demand-cve--cisa-kev-lookup-crateslw-routersrccvers-feature-cve).
- **Home mode** *(next release)*: at home a sign-in does not end while you use it.

Details of each part: [Features](docs/FEATURES.md). What linkwatch cannot see: [Limits](docs/LIMITS.md).

---

## Build and package

To install a release, use the 3 steps at the top. This section is for other CPU types and local changes.

### Build from source (static musl or native release)

```sh
cargo build --release --locked
```

*(Next release.)* The features `cve` and `alerts` use the crate `ring`, which has C and assembly parts. The build needs a C compiler: `gcc` or `clang` of your system for a native build. A static cross-build to arm64 needs `clang` and `rust-lld`, and no musl or arm64 C library:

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
sudo -u linkwatch linkwatch check
sudo systemctl start linkwatch
```

#### Cargo features

Three extensions are cargo features. All are in `default`, so a normal build has them.

| Feature | What it adds | Crates |
|---|---|---|
| `router-audit` | Router probes (UPnP, SNMP, TR-064, OpenWrt, MikroTik, HTTP banner) and the gateway port check | `snmp2`, `md-5` |
| `cve` | On-demand CVE / CISA KEV lookup over HTTPS | TLS stack |
| `alerts` | ntfy alerts | TLS stack |

The TLS stack is `rustls`, `ring` (1.1.1: `rustls-rustcrypto`), `tokio-rustls` and `webpki-roots`. Only `cve` and `alerts` need it. To build the core alone, run `cargo build --release --locked --no-default-features`. To keep some features, run for example `cargo build --release --locked --no-default-features --features alerts`.

A config file works in every build. In a build without a feature, its section is still read. The web endpoint of that feature answers `404` with "not built with the `…` feature". `sudo linkwatch check` skips the gateway port item, with a note.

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

To install the service without a package:

```sh
cp target/release/linkwatch deploy/
sudo deploy/install.sh
sudo systemctl start linkwatch
```

The script installs the configuration `packaging/linkwatch.toml`, if there is none. To remove the service, run `sudo deploy/install.sh --uninstall`.

> **Dual-interface routing on one subnet:** Running Wi-Fi and Ethernet in the same LAN subnet requires `arp_ignore=1`, `arp_announce=2`, and loose `rp_filter` (configured by `deploy/90-linkwatch.conf` and verified by `sudo linkwatch check`). These ARP and `rp_filter` values apply to all interfaces of the host. See "Kernel settings" in [docs/INSTALL.md](docs/INSTALL.md) for what they change and how to remove them.

---

## CLI Usage

The service reads `/etc/linkwatch/linkwatch.toml`. Each command reads it too (1.1.1: only `level` and `mark`; the others need `--config`). `--config <file>` (or the variable `LINKWATCH_CONFIG`) names another file. `--data-dir <dir>` replaces `data_dir`. Only root and the user `linkwatch` can read the configuration and the data, so use `sudo`:

```sh
sudo linkwatch sessions
```

| Command | What it does |
|---|---|
| `check [--deep] [--lang en\|uk]` | Checks the computer before a measurement, and says what spoils which conclusion ([Advisor](docs/ADVISOR.md)). `--deep` adds about 10 s of self-tests |
| `check --alert-test` | Sends one test push |
| `run [--point ID] [--label TXT] [--new-session] [--no-web]` | The measurement and the web UI; the service runs this |
| `sessions` | Lists the recorded sessions |
| `analyze [SESSION] [--router-log FILE] [--json]` | The report of one session, as Markdown or JSON |
| `compare S1 S2 [S3...] [--tolerance-s 2.0] [--json]` | Compares sessions, for example of two rooms |
| `support-report [SESSION...] [--audience isp\|landlord\|admin] [--lang en\|uk] [--redact standard\|strict\|none] [--format text\|md\|html\|json] [--router-log FILE] [--tolerance-s 2.0] [--evidence]` | The report for another person |
| `mark [--note TEXT] [--ago SECONDS]` | Marks a bad moment |
| `level [basic\|diagnose\|deep] [--hours N] [--off]` | Shows or sets the [evidence level](docs/INSTALL.md#evidence-level-basic-diagnose-deep-optional) |
| `evidence [SESSION] [KEY] [--format text\|json]` | Lists the evidence bundles of a session, or shows one |
| `calibrate [--seconds 60]` | Measures the idle noise of each path. No report uses it yet |
| `config [--show-secrets]` | Prints the configuration in force. Secrets show as `"<hidden>"` |
| `web token [--new] [--qr]` | Shows or replaces the web token, and shows the addresses to open |
| `web approve [CODE] [--view --name NAME]`, `web guests`, `web revoke NAME\|--all` | Lets browsers in and ends their access |
| `web open`, `web devices`, `web home [on\|off\|everyone on\|everyone off]` | *(next release)* Sign in on this computer, list devices, [home mode](docs/INSTALL.md#home-mode) |

`analyze`, `compare` and `support-report` accept `--reclassify`: compute the path states of an old session again with the rules of this version. `linkwatch <command> --help` shows each option.

The web UI listens on `0.0.0.0:8080` when the token comes from the token file that the first install makes, else on `127.0.0.1:8080`. `[web] listen` in the configuration wins.

---

## Session Data Layout

`<data_dir>/<session>/`:

```text
meta.json                 session ID, start time, host/host_id, point, fingerprint, full config
samples-YYYYMMDD.jsonl    per-second interface probes & path state
events-YYYYMMDD.jsonl     state/verdict changes, roaming, disconnects, security alerts, heartbeats
wifi-YYYYMMDD.jsonl       station telemetry, channel survey, scans (with security/WPS/PMF IEs)
speed-YYYYMMDD.jsonl      periodic download speed tests
host-YYYYMMDD.jsonl       state of the measuring computer, UPnP router data, LAN device counts
heartbeat                 the last time the monitor was alive
summary.json              written at a normal stop
evidence/                 the data around each outage and mark
```

Old daily files compress automatically to `.jsonl.gz`.

The package configuration deletes day files older than 30 days, and the oldest days above 1 GiB (`[storage.retention]`). The code default is off.

---

## Documentation

For users:

- [**Install and first measurement**](docs/INSTALL.md): install, first run, result, report, daily use, update, remove.
- [**Playbooks**](docs/PLAYBOOKS.md): what to do for a symptom.
- [**Limits**](docs/LIMITS.md): what linkwatch cannot see.
- [**Features**](docs/FEATURES.md): reference of the probes, the router check, the configuration rules, the site file and the web API.
- [**Advisor**](docs/ADVISOR.md): the codes of `sudo -u linkwatch linkwatch check`.
- [**Changelog**](CHANGELOG.md).

For developers: [Architecture](docs/ARCHITECTURE.md), [Module contracts](docs/CONTRACTS.md), [Decisions](docs/adr/), [Roadmap](docs/ROADMAP.md), [Adding a UI language](docs/I18N.md), [Failure scenarios](docs/FAILURE-SCENARIOS.md), [Host isolation scenarios](docs/HOST-ISOLATION-SCENARIOS.md), [Diagnostics methods](docs/DIAGNOSTICS-METHODS.md), [Incident attribution](docs/INCIDENT-ATTRIBUTION.md), [Support report design](docs/SUPPORT-REPORT-DESIGN.md), [UI design](docs/UI-DESIGN.md), [UI demo](docs/ui-demo.md), [Store limits](docs/STORE.md), [Deployment scenarios](docs/DEPLOYMENT-SCENARIOS.md).

See [examples/linkwatch.toml](examples/linkwatch.toml) and [examples/site.toml](examples/site.toml) for commented configuration files.

---

## License

**[PolyForm Shield 1.0.0](LICENSE.md)** (`Required Notice: Copyright (c) 2026 OlehDzhumyk`). Free to use, modify, and share for personal or internal business purposes (preserving notice), excluding competing products or services. Source-available (not OSI open-source).
