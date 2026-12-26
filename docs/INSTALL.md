# Install and First Measurement

This guide is for a person who does not know the project. Do the steps in order.
The result is a monitor that records one night (or more) in one room and a report that tells
where the connection breaks: Wi-Fi, router, line, or internet.

**Version.** This guide is for the next release. The newest release is 1.1.1, and it does not have the
parts with the mark *(next release)*. For 1.1.1, read
[the guide of 1.1.1](https://github.com/OlehDzhumyk/linkwatch/blob/v1.1.1/docs/INSTALL.md) with these corrections:

- In step 2, use `V=1.1.1`.
- Put `sudo` before each `linkwatch` command of steps 7 and 8.
- Put `--config /etc/linkwatch/linkwatch.toml` after `linkwatch` in each command.

`linkwatch --version` shows your version.

**The configuration file and the commands.** The service and each command read
`/etc/linkwatch/linkwatch.toml`. `--config <file>` (or the variable `LINKWATCH_CONFIG`) names another
file, and `--data-dir <dir>` replaces only `data_dir`. Only root and the group `linkwatch` can read the
file, so use `sudo`. Without the permission a command stops and says so. Only a report on a session folder that
you name, or with `--data-dir`, works without the file, and it prints a note.

## 1. What you need

- A Linux computer that stays in the room under test: a mini-PC, a Raspberry Pi (64-bit OS),
  or a laptop on mains power. It needs systemd and Linux 5.7 or newer. Debian and Ubuntu are tested. The arm64 package
  is tested in containers; there is no record of a test on a real Raspberry Pi. The
  `.rpm` package *(next release)* is tested only in containers with systemd, not on a real computer.
- A connection to the network under test: Wi-Fi, an Ethernet cable to a router LAN port, or
  both. Use both if you can. With two paths, `linkwatch` can tell a Wi-Fi fault from a router or
  ISP fault. Without the cable, a support pack for the ISP gets low readiness.
- About 1 GB of free disk space. The package configuration keeps the data of at most 30 days and
  at most 1 GiB (`[storage.retention]`).

### Ethernet only, Wi-Fi later (headless board)

You can start with the cable only. With one path, `linkwatch` says less. It cannot find a Wi-Fi
fault. It names a layer only for a fault beyond the router (line, internet, or DNS) when the router
still answers. For other faults it says that it saw one path only.

`linkwatch` never joins a Wi-Fi network and never asks for a Wi-Fi password. Your OS does that,
now or later. With NetworkManager, for example: `nmcli device wifi connect "<network>" --ask`.
With netplan, a `wifis:` block, for example:

```yaml
network:
  version: 2
  wifis:
    wlan0:
      dhcp4: true
      access-points:
        "<network>":
          password: "<password>"
```

- Without `[[interfaces]]` in the configuration, a Wi-Fi adapter that exists when the service
  starts is monitored. It counts in the verdict after its first connection. Until then `check`
  shows `WARN wifi <name>  path not connected` (code `wifi_not_connected`) with these steps.
- Without `[[interfaces]]`, an adapter that you add after the start (for example a USB adapter)
  is monitored within 10 s, with no restart. The service also starts with no interface at all:
  it waits, and `check` says "no network interface to monitor yet". With `[[interfaces]]`, only
  the listed names are monitored.
- If `check` shows `FAIL rfkill wlan`, the Wi-Fi radio is blocked. Run `rfkill unblock wifi`.
  Or list only the Ethernet interface under `[[interfaces]]` (step 4), and add Wi-Fi there later.

## 2. Get the package

Each release on [GitHub](https://github.com/OlehDzhumyk/linkwatch/releases) has ready `.deb` and `.tar.gz` files for
`amd64` and `arm64`. The releases after 1.1.1 also have `.rpm` files (see "Fedora, Rocky Linux and
other rpm systems" below).

1. Find your CPU type: `dpkg --print-architecture`. It prints `amd64` (most PCs) or `arm64`
   (Raspberry Pi with a 64-bit OS). For another value, build the package yourself (below).
2. Open the releases page and read the number of the newest version. Set it:
   ```sh
   V=1.1.1                      # the newest version on the releases page
   ```
   A version with a suffix such as `-rc.1` is a release candidate. Its file is
   `linkwatch_1.0.0-rc.1_amd64.deb`.
3. Download the package for your CPU type. Run one line:
   ```sh
   wget https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/linkwatch_${V}_amd64.deb   # amd64
   wget https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/linkwatch_${V}_arm64.deb   # arm64
   ```
4. Check the file. The result must show `OK`:
   ```sh
   wget https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/SHA256SUMS.txt
   sha256sum -c --ignore-missing SHA256SUMS.txt
   ```

To build the package yourself (other CPU types, or local changes):

1. Install Rust: `curl https://sh.rustup.rs -sSf | sh` (accept the defaults).
2. Get the source code: `git clone https://github.com/OlehDzhumyk/linkwatch && cd linkwatch`.
3. Build: `cargo build --release --locked`. It needs a C compiler (`gcc` or `clang`).
4. Make the package: `packaging/build-deb.sh target/release/linkwatch`
5. The package is in `target/deb/linkwatch_<version>_<arch>.deb`.

### Fedora, Rocky Linux and other rpm systems

*(Next release.)* 1.1.1 and older have no `.rpm` file. The releases after 1.1.1 have one for `x86_64` and `aarch64`.
Find your CPU type with `uname -m`, set `V` as above, and run one line:

```sh
curl -fLO https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/linkwatch_${V}.x86_64.rpm    # x86_64
curl -fLO https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/linkwatch_${V}.aarch64.rpm   # aarch64
```

Check the file. The result must show `OK`:

```sh
curl -fLO https://github.com/OlehDzhumyk/linkwatch/releases/download/v$V/SHA256SUMS.txt
sha256sum -c --ignore-missing SHA256SUMS.txt
```

To build the package yourself:

1. Install Rust and get the source code, as above.
2. Install the packaging tool: `sudo dnf install rpm-build`.
3. Build: `cargo build --release --locked`
4. Make the package: `packaging/build-rpm.sh target/release/linkwatch`
5. The package is in `target/rpm/linkwatch_<version>.<arch>.rpm`. `<arch>` is `x86_64` or
   `aarch64`.

Such a binary needs a C library as new as that of the build host. Build on the computer that will
run it, or on an older system.

## 3. Install

```sh
sudo dpkg -i linkwatch_<version>_<arch>.deb             # Debian, Ubuntu, Raspberry Pi OS
sudo dnf install ./linkwatch_<version>.<arch>.rpm       # Fedora, Rocky Linux
```

Both packages do the same. They have the same files at the same paths. The `.rpm` has no
signature, so `dnf` says that it skipped the signature check. If `firewalld`
blocks port 8080, the web UI does not open from another device. To open the port, run
`sudo firewall-cmd --permanent --add-port=8080/tcp && sudo firewall-cmd --reload`.

The package:
- creates the system user `linkwatch`,
- installs `/etc/linkwatch/linkwatch.toml` (it never overwrites your copy),
- on the first install, makes a web token in
  `/etc/linkwatch/web-credentials.toml` (mode 0640, owner `root:linkwatch`). linkwatch refuses
  this file when it is wider than 0640 or not owned by root. It does not print
  the token, because apt writes its output to logs. It prints `sudo linkwatch web token`,
- installs `/etc/sysctl.d/90-linkwatch.conf` and applies it (see "Kernel settings" below). If the
  system refuses it (for example in a container), the install goes on and prints one line,
- *(next release)* installs a menu entry for a desktop (see "Open the web UI" in step 6). A computer without a
  desktop needs nothing for it,
- enables `linkwatch.service` on the first install and on an install after a removal, but does
  **not** start it. It enables the service also when systemd does not run, for example in an image
  build. An update does not enable a service that you disabled *(next release; an update to 1.1.1 or
  older enables it again)*. An enabled service starts at the next boot, also when you did not start it.

### Kernel settings

The file `/etc/sysctl.d/90-linkwatch.conf` sets these values:
- `net.ipv4.ping_group_range = 0 2147483647`. This lets the service send ICMP echo without
  root rights. `sudo -u linkwatch linkwatch check` reports `icmp permission` FAIL if this
  value is missing. `sudo linkwatch check` runs as root and never shows this FAIL.
- `net.ipv4.conf.all.arp_ignore = 1` and `net.ipv4.conf.all.arp_announce = 2`. The kernel
  answers ARP only on the interface that owns the address.
- `net.ipv4.conf.all.rp_filter = 2` and `net.ipv4.conf.default.rp_filter = 2`. The kernel
  uses the loose reverse-path filter.

The ARP and `rp_filter` values apply to all interfaces of the host. The monitor needs them
only when Wi-Fi and Ethernet sit in the same subnet. On a typical home host they are safe.
Many distributions use `rp_filter = 2` already. A host with one interface sees no change.
A host that acts as a router or firewall can see a change. Check it before you install.

To remove these settings:
1. Run `sudo rm /etc/sysctl.d/90-linkwatch.conf`. An update does not bring the file back.
2. Reboot the host, or set the old values by hand with `sysctl -w`.
3. If you remove the `ping_group_range` line, the service cannot ping. Set it in another file.

Removing the package does not reset the running values. `sudo dpkg -r linkwatch` also keeps the
file, so the values apply again at each boot. `sudo dpkg -P linkwatch` (purge) and
`sudo dnf remove linkwatch` remove the file; the values then stay until the next reboot.

### TLS and webhook tokens

TLS protects two things: the CVE lookup and the `[alerts]` webhooks. linkwatch uses `rustls` with
the crypto library `ring`. It checks the certificate and the host name against the public root
certificates. A server with a certificate of your own CA is refused. A webhook bearer token travels
over this TLS stack. Use a token that you can revoke. Do not reuse it elsewhere.
1.1.1 uses another crypto library, `rustls-rustcrypto`: a pre-release with no audit.

## 4. Configure

Open the configuration: `sudo nano /etc/linkwatch/linkwatch.toml`

1. Name the interfaces (find the names with `ip link`). Without `[[interfaces]]`, all physical
   interfaces are monitored.
   ```toml
   [[interfaces]]
   name = "wlo1"
   role = "wifi"
   [[interfaces]]
   name = "enp1s0"
   role = "ethernet"
   ```
2. Name the place of this measurement. Use one point name per room:
   ```toml
   [site]
   point = "B1/F6/R2"      # building / flat / room
   label = "room 2"
   ```
3. Optional: to get a floor plan in the **Map** tab, describe your rooms in a site file. Copy the
   example and edit it:
   ```sh
   sudo cp /usr/share/doc/linkwatch/examples/site.toml /etc/linkwatch/site.toml
   ```
   Then add the file. Change the `[site]` block of point 2; do not add a second one. The service does
   not start when the file has the same block two times:
   ```toml
   [site]
   file = "/etc/linkwatch/site.toml"
   point = "B1/F2/R3"      # a point that exists in the site file
   ```
   With a site file, `point` must be a point of that file. If not, the service does not start.
   Without a site file, the point is free text.
4. The web UI needs no configuration on a new install: it listens on the home network
   (`0.0.0.0:8080`, IPv4) and asks for the token of the token file (step 6 shows how to open it).
   Read "Web UI security: plain HTTP" in step 6. Change `[web]` only when you want one of these:
   - UI on this computer only: `listen = "127.0.0.1:8080"`.
   - One address or IPv6: set `listen` to it. The address must exist when the service starts.
     A global IPv6 address can be reachable from the internet.
   - Your own token (16 or more characters of `A-Z a-z 0-9 _ -`): `token = "..."`. It wins over
     the token file. Set `listen = "0.0.0.0:8080"` too: with your own token the default is this
     computer only. `sudo linkwatch web token` shows your token,
     but `--new` does not change it.

   With a token, `view = "open"` in `[web]` lets everyone on the network read the UI without the
   token. Changes still need the token. The UI shows addresses, Wi-Fi names and neighbour
   networks, so use `open` only on a network that you trust.
5. Save the file. If the service runs, restart it: `sudo systemctl restart linkwatch`.

### Evidence level: `basic`, `diagnose`, `deep` (optional)

The level sets what extra evidence the service collects. The default is `basic`: no extra
permission. `sudo linkwatch level` shows the level in force.

**`diagnose`: the system journal.** At `basic` the service does not read the system journal. Each
session then has one `log_fact` entry `not_seen` (`why: permission`): kernel and network-service
facts are unknown, not absent. To give the service read access to the journal:

```sh
sudo linkwatch level diagnose
sudo systemctl daemon-reload && sudo systemctl restart linkwatch
```

The first command sets `[evidence] level = "diagnose"` in the config and writes the drop-in file
`/etc/systemd/system/linkwatch.service.d/50-evidence-diagnose.conf`
(`SupplementaryGroups=systemd-journal`). The service then reads the kernel lines and the lines of
NetworkManager, wpa_supplicant, iwd, systemd-networkd, dhcpcd and dhclient, from the time it
starts. It stores only a template id and typed fields (driver, monitored interface, reason code)
for a fixed list: Wi-Fi firmware restart, USB disconnect and reset, transmit timeout, OOM kill,
supplicant disconnect, DHCP failure. It never stores the text of a line. The cost: the group can
read the logs of every service on this computer. `ProtectKernelLogs=yes` and `PrivateDevices=yes`
stay. To go back, run `sudo linkwatch level basic` and the restart command again.

**`deep`: more samples for a limited time.** `deep` polls Wi-Fi each second, the channel survey
each 2 s and the host each 5 s, and scans at most each 10 min. It needs no restart and starts no
new session:

```sh
sudo linkwatch level deep --hours 24   # 1 to 72 hours, default 48
sudo linkwatch level deep --off        # end it before the time
```

The owner can also set and end `deep` in the **Diagnostics** tab of the web UI (**Evidence level**). At the end time, after
72 h of uptime, or when the disk is low, the configured level comes back by itself.
`sudo linkwatch check` shows a level that is set but not met, for example
`WARN evidence level diagnose: set, not met (journal not readable)`.

### The group `netdev` (optional, with a risk)

<!-- The log of the service names this heading (crates/lw-run/src/managers_task.rs). -->

On Debian and systems made from it, wpa_supplicant and iwd (the programs that connect the Wi-Fi)
answer only root and the group `netdev`. The package and the service do not add linkwatch to this
group. This is a decision of the project, because the group has a risk.

**Without the group** (the default) linkwatch works as usual. Only these codes are missing: the reason
of a Wi-Fi disconnect (from wpa_supplicant) and the Wi-Fi state (from iwd). They are unknown, not
absent: the session has a `manager` event `not_seen`, and the log of the service gives the reason and
names this part of the guide. The `why` of the event is `permission`, or `not_running` when linkwatch
started before the program.

**With the group** a session stores these codes. No report uses them yet. Most people do not need this.

**Warning: a member of `netdev` can become root on some systems.** It can make a vulnerable
wpa_supplicant write files as root ([Debian bug 1148985](https://bugs.debian.org/1148985)). linkwatch
only reads. But an attacker who takes over the service gets the rights of the group. On 2026-12-22,
Debian 12 was vulnerable, Debian 13 had the correction only in the security archive, and sid was
corrected. Also with the correction, a member can change network connections: for example disconnect
the Wi-Fi or join another network.

Check your system first (Debian):

1. Run `zgrep 1148985 /usr/share/doc/wpasupplicant/changelog.Debian.gz`. A line with this number means
   that the installed package has the correction. No line: do not add the group.
2. Compare the version with the state of your Debian release in the
   [Debian security tracker](https://security-tracker.debian.org/tracker/TEMP-1148985-A50803). The
   command `dpkg-query -W wpasupplicant` shows your version. The tracker can give this page a new name;
   the bug page above stays.
3. Restart the computer after an update of wpasupplicant. Until then the old program runs.

On Ubuntu or Raspberry Pi OS, look for this bug in the security notices of that system. If you are not
sure, do not add the group.

To add linkwatch to the group:

```sh
sudo usermod -aG netdev linkwatch && sudo systemctl try-restart linkwatch
```

To remove it:

```sh
sudo gpasswd -d linkwatch netdev && sudo systemctl try-restart linkwatch
```

`id linkwatch` shows the groups. Your choice stays after an update of the package, and after a removal
and a new install. It ends when the user `linkwatch` is deleted: with `sudo dpkg -P linkwatch`, or with
`sudo userdel linkwatch`.

On Fedora the group does not help with wpa_supplicant: it answers only root. Do not make the group for
it. iwd answers root and the groups `wheel` and `netdev` there. Do not use `wheel` for this: it gives
`sudo` rights.

## 5. Check before the run

The service also runs this check itself at each start (without the web port line and without a
Wi-Fi scan) and shows the result in the web UI, in the **Start check** card (step 6). Run it by
hand before the first start, so that you can correct the host first:

```sh
sudo -u linkwatch linkwatch check
```

Each line starts with `ok`, `info`, `WARN`, or `FAIL`. Every `WARN` and `FAIL` line has a `fix:`
line below it. An `info` line needs no action.

- Correct every `FAIL` line, then run the check again.
- Read every `WARN` line. Most of them are settings of the computer that can look like a
  network fault: Wi-Fi power-save, USB autosuspend, a VPN, a bad cable, two network
  managers, Bluetooth on 2.4 GHz. Correct them if you can.
- `wifi scan ... needs CAP_NET_ADMIN` is normal for this manual check. The service has the
  permission.
- Read the `target network` lines. They name the network that each interface measures (Wi-Fi
  name, gateway, subnet). They also say if the next start continues the last session or opens a
  new one. These lines show your Wi-Fi name and addresses, so remove them before you send the
  output to a person.

### Keep one network for the whole run

When an interface joins another network, linkwatch ends the session and opens a new one. So keep
auto-connect on for the target Wi-Fi only. With NetworkManager:

1. List the saved connections: `nmcli connection show`
2. For each other Wi-Fi connection, run
   `sudo nmcli connection modify "<other>" connection.autoconnect no`
3. After the measurement, set `connection.autoconnect yes` again where you want it.

Optional, before a long run:
- `... check --deep` adds about 10 s of active self-tests: timer delay, loopback RTT, CPU and
  disk pressure, and a proof that replies arrive on the interface that sent the probe.
- `... calibrate --seconds 60` measures the idle noise of every path and writes
  `/var/lib/linkwatch/calibration.json`. Keep the device and the network idle while it runs.
  The file is informational. `analyze` and `compare` do not read it yet.

## 6. Start the measurement

```sh
sudo systemctl start linkwatch
systemctl status linkwatch          # must show "active (running)"
journalctl -u linkwatch -n 20       # shows the session name, e.g. 20261128T003520Z_B1_F6_R2
```

Let it run for at least one full night (6 hours or more). Do not use the computer for large
downloads during the run. If you do, the report marks that time as the observer's own traffic.

### Open the web UI

**With the token** (each version, each device):

1. On the measuring computer, run `sudo linkwatch web token`. It shows the token and the
   addresses of the UI. A person who cannot run sudo asks a person who can.
2. On a phone or a computer in the same network, open one of the addresses, for example
   `http://<computer-address>:8080/`. On the measuring computer, `http://127.0.0.1:8080/` also works.
3. Paste the token on the sign-in page (English or Ukrainian). The page shows no data.

For a phone, `sudo linkwatch web token --qr` shows a QR code in the terminal: scan it with the camera.

**On the measuring computer without the token** *(next release)*:

1. Run `sudo linkwatch web open`. It shows a link, for example `http://127.0.0.1:8080/open?code=...`.
2. Open the link in a browser on this computer. It works once, for 60 seconds.

This browser then has host rights: only it and the commands with sudo can give another browser full
access, and it can end every sign-in. The sign-in works only on this computer and only at the address
of the link (not at `localhost`). At most 4 browsers have it; a new one replaces the one with the
oldest use. Read the limit about other ports of this computer in [LIMITS](LIMITS.md#access-to-the-web-ui).

**The app menu** *(next release)*: on a desktop, the entry **linkwatch** opens `http://127.0.0.1:8080/`.
It holds no token. If `[web] listen` has another port or address, make a bookmark in the browser.

Good to know:

- A browser keeps the sign-in for 90 days; [home mode](#home-mode) renews it at home.
- Do not send the token in a chat: whoever has it controls the measurement.
- `http://<computer-address>:8080/?token=<token>` also signs in. The browser history can keep this
  address with the token, so use the sign-in page on a shared device.
- If the address of the computer changes, open the new address and sign in again. A DHCP
  reservation in the router keeps the address. `http://<hostname>.local:8080/` works when the
  computer runs an mDNS responder (for example avahi). The package does not install one.

#### Sign out devices

In 1.1.1, all browsers with full access share the token: `sudo linkwatch web token --new` signs out all
of them, and `web revoke` ends view-only access only. In the next release each browser has its own sign-in:

- **One device:** run `sudo linkwatch web devices`, then `sudo linkwatch web revoke <name>`. Its next
  request gets the sign-in page. The view-only devices that it approved are signed out too.
- **All other devices:** run `sudo linkwatch web revoke --all`. The token stays the same. Browsers on
  the measuring computer that signed in with `web open` stay signed in: end one by its name.
- **Everything,** when another person can know the token: run `sudo linkwatch web token --new`. No
  restart is necessary. If you set your own `token`, change it in the configuration and run
  `sudo systemctl restart linkwatch`.

The page **Access** (menu ⋯) does the same in the browser: see [FEATURES, Access page](FEATURES.md#access-page).

After the update from 1.1.1, a browser that is signed in gets its own sign-in without a question. The
old sign-in ends 90 days after the update.

### The Start check card

For the first 60 minutes after each start of the service, the **Now** view shows the card **Start
check** below "What to do". With a blocking problem the card stays longer.

- It says if something on this computer spoils a conclusion, what to do first, and every `fix:` line.
- After you correct a line, press **Check again**. You can press it one time in 30 seconds. Without
  the owner sign-in, the card shows the command of step 5 instead.
- 15 minutes after the start it shows one summary line for each path: how long it answered, the
  outages and the reply times.
- **Hide** removes the card in this browser until the next start of the service.

### Sign in another browser

A new browser can sign in without the token text.

1. On the new browser, open the address of the UI. The sign-in page shows a code, for example
   `k7mq-2xfp`, and a QR code. The QR code shows only when the address is not `localhost`.
2. Approve the code in one of two ways:
   - Scan the QR code with a phone that is signed in with full access. The phone shows the code, the
     browser and its address. Make sure that it is the browser in front of you, then press "Allow".
     In the next release a phone gives view-only access only.
   - On the measuring computer, run `sudo linkwatch web approve k7mq-2xfp`. This gives full access.
     Without a code, the command lists the browsers that wait. In the next release the first 4
     characters are enough, and a browser that signed in there with `sudo linkwatch web open` can do
     the same on the page **Access**.
3. The new browser opens the UI within 2 seconds.

A code works for 5 minutes and only once. A restart of the service ends all codes: reload the
sign-in page for a new one. The token field stays on the page, under "Sign in with the token".
When a command says "the web token was not sent", another program holds the port, or the command
cannot see who holds it. The text names the reason and the next step.
When a command says "The linkwatch service does not answer", the service is stopped, or it could not take
the port. The measurement runs in the second case, but the web UI does not. See the cause:
`sudo journalctl -u linkwatch | grep "web UI not available"`.

- Another program holds the port: stop it and wait. The service tries again, at most 60 seconds apart. No
  restart is necessary.
- The address of `[web] listen` is not on this computer: it comes later (for example with the network), or
  it is wrong. The service tries again too, and needs no restart when the address comes. Correct a wrong
  address in the configuration, then run `sudo systemctl restart linkwatch`.
- Another cause, for example no permission for the port: the service does not try again. Correct the cause
  or change `[web] listen`, then run `sudo systemctl restart linkwatch`.

### Give a guest view-only access

A guest (a second phone, a technician) can see the measurement but cannot change it.

1. Approve the guest code as in "Sign in another browser". On the Allow page, "View only" is the
   default. Type a name for the device, for example `tablet`. Or, on the measuring computer, run
   `sudo linkwatch web approve k7mq-2xfp --view --name tablet`.
2. The guest browser shows the UI with the pill "View only".
3. To see the guests, run `sudo linkwatch web guests`.
4. To end the access of one guest, run `sudo linkwatch web revoke tablet`. Its next request gets
   the sign-in page, and an open live view stops within 1 second.

A guest cannot approve a browser, see or revoke the guests, switch the session, start a check or
mark "Bad now" (see "Daily use"). At most 36 devices can be signed in, with full or view-only access
together (1.1.1: 20 guests). The service keeps only a SHA-256 hash of each key, in `web-guests.toml`
in the data directory (mode 0600). When `sudo linkwatch check` says that this file is not valid, run
`sudo linkwatch web revoke --all`, then sign in again.

### Home mode

*(Next release.)* Home mode is off until you turn it on. It tells linkwatch which network is your home. Then:

- **At home**, linkwatch does not ask again for a device that you already let in: the first use on a day
  moves the end of its access to 90 days from then.
- **At home**, a new measurement starts without a question: the page shows 5 s with "Cancel". Each browser with full access
  sees it and can cancel it. It also starts when you close the page. Not at home the page asks first, as before.
- **Not at home**, the end date stays, and a phone cannot let another device in. Only the measuring computer can.

Home mode alone lets nobody in. A new device still asks once, also at home. A separate choice changes this: see
[Full access for everyone at home](#full-access-for-everyone-at-home).

**In the web UI**, in the browser on the measuring computer (`sudo linkwatch web open`): the "Now" view asks "Is this your home
network?". Press "Yes, set up", read the network that it shows, and press "This is my home". After "No" it does not ask about this network again; the
menu ⋯ → "Home mode" still has "Turn on". The mark in the top bar ("Home", "Not home", "Router changed") opens the same card.
"Turn off" is there on each device with full access. Only the measuring computer turns the mode on or confirms a new router.

**With commands:**

1. On the measuring computer, run `sudo linkwatch web home`. It shows the networks of now and if this computer is at home.
2. Run `sudo linkwatch web home on`. It shows the router and the Wi-Fi name. Type `yes` if this is your home.
   For a script: `sudo linkwatch web home on --yes`.
3. To turn it off, run `sudo linkwatch web home off`. It does not ask. The devices stay signed in until their end date.

Your home is one router (its MAC address) and at most 4 of its Wi-Fi names. A cable counts by its router only.

- **A new router:** the state is then "the router is different", and nothing counts as home. If you replaced the router, run
  `sudo linkwatch web home on` again. It shows the old and the new router first. If you did not replace it, do not confirm: it can
  be a copy of your network.
- **A second Wi-Fi name of the same router** (5 GHz, for example): connect to it and run `sudo linkwatch web home on` again.
- **A Wi-Fi without a password** (also OWE and WEP) cannot be your home.
- **"does not know yet if this Wi-Fi has a password":** linkwatch reads this from a Wi-Fi scan. The text says when the next
  scan comes. With `scan_s = 0` in the configuration there is no scan: set another value, run
  `sudo systemctl restart linkwatch` and wait about 1 minute.
- **"the router has a permanent neighbour entry":** find it with `ip neigh show nud permanent` and delete it with
  `sudo ip neigh del <router-address> dev <interface>`. If a program or a network configuration made it, remove it there too.
- **"the file of the home network is not valid":** `sudo linkwatch check` names the reason. `sudo linkwatch web home on` writes a new file.

The record is `web-home.toml` in the data directory (mode 0600). No log line and no support pack has the network name or the MAC
address. What home mode cannot see: [LIMITS](LIMITS.md).

#### Full access for everyone at home

*(Next release.)* This choice is off until you turn it on. With it, **each device on your home network has full access without a sign-in**: it
reads all data and controls the measurement. Use it only when you trust each device there.

**In the web UI** on the measuring computer: turn home mode on, open its card, select "Full access for everyone on the home network" and press
"Yes, open to all". While it is on, the top bar of every page says "Home · open to all" (a narrow page on the measuring computer says "Not home", "Router changed" or "Home: not known" while this is so), and each device with full access can turn it off there.

**With commands:**

1. Turn home mode on (above).
2. Run `sudo linkwatch web home everyone on`. It shows the home network and who gets in. Type `yes`.
   For a script: `sudo linkwatch web home everyone on --yes`. It starts in some seconds.
3. To turn it off, run `sudo linkwatch web home everyone off`. It does not ask.

`sudo linkwatch web home` and `sudo linkwatch check` say when it is on.

- **"Each device" is also** a guest, a TV, a camera, and **a device that you revoked**. To keep one out, turn the choice off, or
  change the Wi-Fi password.
- **A proxy or a VPN box on another device of your network** can give the same access to its users outside: linkwatch sees only the address
  of the box.
- A device without a sign-in cannot see, approve or revoke devices. It gets no key, so nothing stays when the choice ends.
- **A browser with an old sign-in** (from before each browser had its own key) cannot manage devices while the choice is on: sign in with the token again.
- A device without a sign-in can probe only the router of your home network. It cannot name another address. If you set `[router] upnp_url` to
  another host, its UPnP probe also goes to that host.
- **When the access without a sign-in stops**, an open page tries again for 30 seconds before it shows the sign-in page. A short Wi-Fi fault of the
  measuring computer also stops it.
- **Not at home**, and through the router, a VPN, a container or IPv6, a device needs a sign-in as before. On the measuring computer
  too: use `sudo linkwatch web open`.
- **These end the choice**, and it does not come back alone: `web home everyone off`, `web home off`, `web home on` (a new router, and
  also the same network), `web revoke --all`, `web token --new`.
- **A device still gets the sign-in page:** run `sudo linkwatch web home`: the state must be "at home". Each network interface of the
  measuring computer in the same address range must be a measured path at home. When the Wi-Fi is in this range, linkwatch must know that it
  has a password, also for a device that uses the cable address. A `Host` name must be an address, a name without a dot, or a name that ends with `.local`,
  `.lan`, `.home.arpa` or `.internal`.

### Security on a shared host

Two kernel settings of "Kernel settings" apply to the whole host, not only to linkwatch. An
admin of a host that other people use must decide on them:
- `net.ipv4.ping_group_range = 0 2147483647` lets every local user open ICMP sockets, not
  only the service.
- `rp_filter = 2` and the `arp_ignore` and `arp_announce` values apply to all interfaces of the
  host, also to a bridge, a VPN or a container network.

### Web UI security: plain HTTP

The UI uses plain HTTP, with no encryption. linkwatch has no HTTPS yet.

- A device that can see the traffic of your network can capture the token or the cookie of a
  browser: on a shared Wi-Fi without client isolation, with ARP spoofing, or from a hacked smart device.
- With the token it can start a new session (this closes the running one), run the router check
  and the CVE lookup, and read all that the UI shows (addresses, Wi-Fi names, neighbour
  networks). The UI cannot run commands on the computer.
- A captured token works until `sudo linkwatch web token --new`. The old token then stops within
  2 seconds. In 1.1.1 a live data feed that is already open can continue: restart the service.
- A captured cookie works until you revoke that browser. In 1.1.1 the cookie holds the token.
- `0.0.0.0:8080` means every IPv4 address of the computer: also a VPN, a container bridge, or a
  guest or public Wi-Fi that the computer joins. The sign-in page is reachable there. Data and
  control still need the token (with `view = "open"`, reading does not).
- If you set your own token, make it long: the length is the protection against a guess.

The limits for wrong tokens, connections and proxies are in [LIMITS](LIMITS.md#access-to-the-web-ui).

`sudo linkwatch config` shows the token and the other secret values as `"<hidden>"`, so you can paste its
output into an issue. `--show-secrets` prints them.

## 7. Read the result

In the web UI, open the **Sessions** tab, select the session and read **Session report**. The report is
available after 60 seconds of data. **Export** saves it as Markdown or JSON.

With commands (`sudo` is necessary: only root and the user `linkwatch` can read the configuration and the data):

```sh
sudo linkwatch sessions               # list sessions
sudo linkwatch analyze <session> > report.md
```

`<session>` is a name from the list. Without a name, `analyze` takes the newest session.

In the report, look first at:
- **Observer trust.** `clean`: the result is about the network. `caution`: short host
  effects, already excluded. `polluted`: the computer itself distorted the measurement.
  Correct the reasons and measure again.
- **Incidents and their cause** (Wi-Fi, router, line, internet, DNS).

What a good result does not cover: [LIMITS](LIMITS.md). What to do for a symptom: [PLAYBOOKS](PLAYBOOKS.md).

### Share the report

Do not send `report.md`: it can hold addresses and Wi-Fi names. Make a support report. It is a
short text for the ISP, the landlord or the router admin.

- In the web UI: **Sessions**, then **Support report**.
- With a command:

```sh
sudo linkwatch support-report <session> --audience isp --lang uk --format md > ticket.md
```

`--audience` is `isp`, `landlord` or `admin`. `--lang` is `en` or `uk`. `--format` is `text`, `md`,
`html` or `json`. `--redact` sets what the report hides:

- `strict`: the default for `isp` and `landlord`. It hides IP addresses, Wi-Fi names, the name of the
  computer and the names of the points. It does not hide a building or room name of the site plan
  in a note or in a router log line (task 0875).
- `standard`: the default for `admin`. It shows these addresses and names.
- `none`: only passwords, tokens and file paths are hidden.

`strict` and `standard` also hide the device half of MAC addresses. The web UI uses the same defaults.
Read the file before you send it: a note or a router log line can hold a name that linkwatch does
not hide.

## Daily use

After step 7, leave the service running. It watches the connection each day. This section sets
up the pushes, the "Bad now" mark, the Statistics view and the digest.
The file `/usr/share/doc/linkwatch/examples/linkwatch.toml` describes the keys.

1. Set up the pushes (ntfy). Make a topic on an ntfy server, then add to
   `/etc/linkwatch/linkwatch.toml`:
   ```toml
   [alerts]
   enabled = true
   webhook_url = "https://ntfy.example.com/linkwatch"   # the URL of your ntfy topic
   lang = "en"            # "en" or "uk": the language of the outage text
   min_outage_s = 60      # an outage must last this many seconds before it sends a push
   # bearer_token = "..." # only when your topic needs a login token
   ```
   Then run `sudo systemctl restart linkwatch`. A push shows no MAC address and no private
   address. Two pushes with the same key come at least `cooldown_s` (300) seconds apart.
2. See that a push arrives. Run
   `sudo linkwatch check`. The `alerts` line says `ok` and the
   host of your ntfy server when the settings are valid. It shows no path and no token. Then
   run
   `sudo linkwatch check --alert-test`. It sends one test push with your URL, token and
   `lang`, and prints `sent: 200` (the HTTP status) or `failed: <reason>`, for example
   `failed: webhook returned HTTP 401` for a wrong token. It exits with code 1 when the push
   fails, and it prints no URL path and no token. It sends nothing while `enabled = false`.
   Without this test, the first push comes at the first outage of `min_outage_s` seconds or
   more, with a host alert (for example a lost clock sync), or with a security event
   (`security_events`, on by default). A wrong topic, token or port
   gives no push then: the service logs a line instead.
   To find it, run `journalctl -u linkwatch | grep "alert delivery failed"`.
3. Mark a bad moment when you feel it. Use one of these:
   - In the web UI, open the **Now** view and press **Bad now**. You can add a note and say
     "it started N minutes ago" (0 to 60).
   - On the computer, run `sudo linkwatch mark --note "call froze" --ago 30`. Both options are
     optional. `--ago` is in seconds (0 to 3600). The service accepts the mark within 5 seconds.

   The service keeps the data around the mark (2 minutes before, 1 minute after). The report
   says what linkwatch saw at that time. One mark per 10 seconds is possible.
   A view-only guest cannot mark: the guest does not see the button, and the API answers
   `403`. Sign in with the token, or approve the browser as owner (step 6), to mark.
4. Read the Statistics view. Open the **Sessions** tab and find **Statistics**. Choose a
   period: day, week, month or all kept data. It shows the availability of each path, the
   outages, who is to blame and the worst hours. An outage that happened while the measuring
   computer was not healthy is not counted as network downtime. The view reads the daily
   summaries, and the summary of a day exists only after that UTC day ends. So the numbers of
   today show only after the UTC day ends. Until then the view counts today as "in progress",
   not as "not measured". On day 1 it says "0 of 1 days measured" and that today is in progress.
5. Turn on the digest (optional): one short push per week or month with the same numbers. Add the
   line to the `[alerts]` block of point 1; do not add a second block:
   ```toml
   [alerts]
   digest = "weekly"      # "weekly", "monthly" or "off" (default)
   ```
   Run `sudo systemctl restart linkwatch`. The digest needs `enabled = true` and a
   `webhook_url`. A weekly digest goes on Monday at 08:00 local time, for the 7 days before. A
   monthly digest goes on the 1st, for the month before. It sends one digest per period. It does
   not send the notes of your marks.

## 8. Measure in another room

1. Stop the service: `sudo systemctl stop linkwatch`
2. Move the computer.
3. Change `point` and `label` in `/etc/linkwatch/linkwatch.toml`.
4. Run the check (step 5), then start the service (step 6).
5. Compare rooms:
   `sudo linkwatch compare <session-1> <session-2> > compare.md`

## 9. Update and remove

- Update: download the new package (step 2) and install it with `sudo dpkg -i`. A running
  service restarts and continues the same session. A stopped service stays stopped. A disabled
  service stays disabled *(next release)*. If you changed the configuration and the new package has a different
  default file, `dpkg` asks which one to use: press Enter to keep yours.
- Remove the program, keep the data: `sudo dpkg -r linkwatch`. The folder `/etc/linkwatch` and the
  file `/etc/sysctl.d/90-linkwatch.conf` stay too. The system user `linkwatch` stays, with its
  groups. If you install the package again, the service does not start by itself: run
  `sudo systemctl start linkwatch`.
- Remove everything, including `/etc/linkwatch`, the sysctl file and the web token:
  `sudo dpkg -P linkwatch`. This also deletes the system user and the group `linkwatch`. A file that
  you put into `/etc/linkwatch` (for example `site.toml`) stays, and then the folder stays too.
  The data in `/var/lib/linkwatch` stays. Delete it yourself if you do not need it: without the
  user `linkwatch`, a new system user can get the same number and then read, change and delete these
  files. If you install again later and the check says `data dir` FAIL, start the service once:
  systemd gives the folder back to `linkwatch`.
  If you set the evidence level `diagnose`, its drop-in file stays too, and the service of a later
  install then has the journal group again. Delete it with
  `sudo rm /etc/systemd/system/linkwatch.service.d/50-evidence-diagnose.conf`.

With an `.rpm` package *(next release)*:

- Update: `sudo dnf upgrade ./linkwatch_<version>.<arch>.rpm`. Your edited configuration stays.
  When the new package has a different default file, `rpm` puts it beside yours as `.rpmnew`.
  A stopped or disabled service stays so.
- Remove the program: `sudo dnf remove linkwatch`. The data in `/var/lib/linkwatch`, the web token
  and the user `linkwatch` stay. The user keeps its groups. An edited configuration file is renamed to
  `/etc/linkwatch/linkwatch.toml.rpmsave`, and an edited `/etc/sysctl.d/90-linkwatch.conf` gets
  the same ending. A later install writes the default sysctl file and applies it. Your edited copy
  stays beside it and has no effect.
- Remove everything except the data: after the removal, run `sudo rm -r /etc/linkwatch` and
  `sudo userdel linkwatch`. `rpm` has no purge. If you set the evidence level
  `diagnose`, delete its drop-in file too (the command is above).
- Install again after a removal: the package puts your `.rpmsave` file back as `linkwatch.toml`
  and writes the default file beside it as `.rpmnew`. It makes no new web token. So the UI listens
  where your configuration says.

An installation with `deploy/install.sh` (no package): run `sudo deploy/install.sh --uninstall`. It removes
the program, the service and the sysctl file. The configuration, the data and the user stay.

### Web token and listen address after an update

An update never opens the UI to the network by itself.

| Case | Token file | The UI listens on |
|---|---|---|
| First install | made | `0.0.0.0:8080` |
| Update, your configuration has a `listen` line | not changed | as before |
| Update from 0.x, configuration that you did not change | not made | `127.0.0.1:8080`, as before |
| Update from 0.x, `[web] token` and no `listen` | not made | `127.0.0.1:8080`, as before |
| Update from 1.0 or later with a token file | not changed | as before |
| `dpkg -r`, then install again | not changed | as before |
| `dpkg -P` (purge) | deleted | – |
| `sudo linkwatch web token --new` on a computer without the file | made | `0.0.0.0:8080` after a restart, if there is no `listen` line |
| `deploy/install.sh` (no package) | made if absent | the same rules |

To move a 0.x installation to the automatic token:

1. In `/etc/linkwatch/linkwatch.toml`, remove the `listen` and `token` lines of `[web]`.
2. Run `sudo linkwatch web token --new`. It says that the UI will listen on the home network.
   Answer `yes`.
3. Run `sudo systemctl restart linkwatch`. The listen address changes only at a start.
4. Run `sudo linkwatch web token` and open an address that it shows.

### Follow releases

`linkwatch` does not check for new versions over the network. Use one of these:

- On the GitHub page of the repository, select **Watch**, then **Custom**, then **Releases**.
  This needs a GitHub account.
- Add `https://github.com/OlehDzhumyk/linkwatch/releases.atom` to a feed reader. No account.

Read the [changelog](https://github.com/OlehDzhumyk/linkwatch/blob/master/CHANGELOG.md) before
you update.

## 10. Problems

| Symptom | What to do |
|---|---|
| `icmp permission` FAIL | `sudo sysctl -p /etc/sysctl.d/90-linkwatch.conf` |
| `data dir` FAIL | Run the check as the `linkwatch` user (`sudo -u linkwatch ...`), not as yourself |
| Service is not `active` | `journalctl -u linkwatch -n 50` shows the error |
| Web UI does not open from the phone | Run `sudo linkwatch web token` and open an address that it shows. Use the same network (a guest Wi-Fi often blocks it). After an update from 0.x, see step 9 |
| The token is lost, or the browser asks for it again | `sudo linkwatch web token` shows it |
| The service does not start after a change of the configuration | `journalctl -u linkwatch -n 50` names the line. A usual cause: the same block, for example `[site]`, two times |
| `cannot read config ... Permission denied` | Use `sudo`: the configuration can hold a token and only root and the `linkwatch` group can read it |
