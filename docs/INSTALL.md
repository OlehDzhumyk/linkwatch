# Install and First Measurement

This guide is for a person who does not know the project. Do the steps in order.
The result is a monitor that records one night (or more) in one room and a report that tells
where the connection breaks: Wi-Fi, router, line, or internet.

## 1. What you need

- A Linux computer that stays in the room under test: a mini-PC, a Raspberry Pi (64-bit OS),
  or a laptop on mains power. Debian, Ubuntu, and Raspberry Pi OS are tested.
- A connection to the network under test: Wi-Fi, an Ethernet cable to a router LAN port, or
  both. Use both if you can. With two paths, `linkwatch` can tell a Wi-Fi fault from a router or
  ISP fault. Without the cable, a support pack for the ISP gets low readiness.
- About 1 GB of free disk space per week of measurement.

### Ethernet only, Wi-Fi later (headless board)

You can start with the cable only. With one path, `linkwatch` says less. It cannot find a Wi-Fi
fault. It names a layer only for a fault beyond the router (line, internet, or DNS) when the router
still answers. For other faults it says that it saw one path only.

`linkwatch` never joins a Wi-Fi network and never asks for a Wi-Fi password. Your OS does that,
now or later. With NetworkManager, for example: `nmcli device wifi connect "<network>" --ask`.

- Without `[[interfaces]]` in the configuration, a Wi-Fi adapter that exists when the service
  starts is monitored. It counts in the verdict after its first connection. `check` shows it as
  `WARN` until then.
- An adapter that you add after the start (for example a USB adapter) needs
  `sudo systemctl restart linkwatch`.
- If `check` shows `FAIL rfkill wlan`, the Wi-Fi radio is blocked. Run `rfkill unblock wifi`.
  Or list only the Ethernet interface under `[[interfaces]]` (step 4), and add Wi-Fi there later.

## 2. Get the package

Each release on [GitHub](https://github.com/OlehDzhumyk/linkwatch/releases) has ready `.deb` and `.tar.gz` files for
`amd64` and `arm64`.

1. Find your CPU type: `dpkg --print-architecture`. It prints `amd64` (most PCs) or `arm64`
   (Raspberry Pi 4/5 with a 64-bit OS). For another value, build the package yourself (below).
2. Open the releases page and read the number of the newest version. Set it:
   ```sh
   V=0.13.0     # the newest version on the releases page
   ```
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
2. Get the source code and go into its folder.
3. Build: `cargo build --release --locked`
4. Make the package: `packaging/build-deb.sh target/release/linkwatch`
5. The package is in `target/deb/linkwatch_<version>_<arch>.deb`.

## 3. Install

```sh
sudo dpkg -i linkwatch_<version>_<arch>.deb
```

The package:
- creates the system user `linkwatch`,
- installs `/etc/linkwatch/linkwatch.toml` (it never overwrites your copy),
- installs `/etc/sysctl.d/90-linkwatch.conf` and applies it (see "Kernel settings" below),
- enables `linkwatch.service`, but does **not** start it on the first install.

### Kernel settings

The file `/etc/sysctl.d/90-linkwatch.conf` sets these values:
- `net.ipv4.ping_group_range = 0 2147483647`. This lets the service send ICMP echo without
  root rights. `linkwatch check` reports `icmp permission` FAIL if this value is missing.
- `net.ipv4.conf.all.arp_ignore = 1` and `net.ipv4.conf.all.arp_announce = 2`. The kernel
  answers ARP only on the interface that owns the address.
- `net.ipv4.conf.all.rp_filter = 2` and `net.ipv4.conf.default.rp_filter = 2`. The kernel
  uses the loose reverse-path filter.

The ARP and `rp_filter` values apply to all interfaces of the host. The monitor needs them
only when Wi-Fi and Ethernet sit in the same subnet. On a typical home host they are safe.
Many distributions use `rp_filter = 2` already. A host with one interface sees no change.
A host that acts as a router or firewall can see a change. Check it before you install.

To remove these settings:
1. Run `sudo rm /etc/sysctl.d/90-linkwatch.conf`.
2. Reboot the host, or set the old values by hand with `sysctl -w`.
3. If you remove the `ping_group_range` line, the service cannot ping. Set it in another file.

Removing the package does not reset the running values. They stay until the next reboot.

### TLS and webhook tokens

Warning: linkwatch uses `rustls-rustcrypto`. This crypto provider is a pre-release and has no
audit. It protects two things: the CVE lookup and the `[alerts]` webhooks. A webhook bearer
token travels over this TLS stack. Use a token that you can revoke. Do not reuse it elsewhere.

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
   Then add the file to the configuration:
   ```toml
   [site]
   file = "/etc/linkwatch/site.toml"
   point = "B1/F2/R3"      # a point that exists in the site file
   ```
   With a site file, `point` must be a point of that file. If not, the service does not start.
   Without a site file, the point is free text.
4. To open the web UI from a phone or another computer, set a listen address and a token
   (16 or more characters of `A-Z a-z 0-9 _ -`):
   ```toml
   [web]
   listen = "0.0.0.0:8080"
   token = "put-a-long-random-string-here"
   ```
   Who gets the token: a person who can run sudo on this computer reads it with
   `sudo grep '^token' /etc/linkwatch/linkwatch.toml`. Other people get it from that person.
   With a token, `view = "open"` in `[web]` lets everyone on the network read the UI without the
   token. Changes still need the token. The UI shows addresses, Wi-Fi names and neighbour
   networks, so use `open` only on a network that you trust.
5. Save the file.

## 5. Check before the run

```sh
sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check
```

Each line starts with `ok`, `WARN`, or `FAIL`. Every `WARN` and `FAIL` line has a `fix:` line
below it.

- Correct every `FAIL` line, then run the check again.
- Read every `WARN` line. Most of them are settings of the computer that can look like a
  network fault: Wi-Fi power-save, USB autosuspend, a VPN, a bad cable, two network
  managers, Bluetooth on 2.4 GHz. Correct them if you can.
- `wifi scan ... needs CAP_NET_ADMIN` is normal for this manual check. The service has the
  permission.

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

Open the web UI: `http://<computer-address>:8080/`. Without the token it shows a sign-in page in
English or Ukrainian: paste the token there. The page shows the `sudo grep` command above and no
data. The browser keeps the sign-in for 90 days. `http://<computer-address>:8080/?token=<token>`
also works: the server sets the cookie and opens the same address without the token. The browser
history can still keep that first address with the token, so prefer the sign-in page on a shared device. To sign out
every device, change the token and run `sudo systemctl restart linkwatch`.

## 7. Read the result

```sh
linkwatch --config /etc/linkwatch/linkwatch.toml sessions               # list sessions
linkwatch --config /etc/linkwatch/linkwatch.toml analyze <session> > report.md
```

In the report, look first at:
- **Observer trust.** `clean`: the result is about the network. `caution`: short host
  effects, already excluded. `polluted`: the computer itself distorted the measurement.
  Correct the reasons and measure again.
- **Incidents and their cause** (Wi-Fi, router, line, internet, DNS).

A short report for the ISP or the landlord (with private data removed):

```sh
linkwatch --config /etc/linkwatch/linkwatch.toml support-report <session> --audience isp --lang uk --format md > ticket.md
```

## 8. Measure in another room

1. Stop the service: `sudo systemctl stop linkwatch`
2. Move the computer.
3. Change `point` and `label` in `/etc/linkwatch/linkwatch.toml`.
4. Run the check (step 5), then start the service (step 6).
5. Compare rooms: `linkwatch compare <session-1> <session-2> > compare.md`

## 9. Update and remove

- Update: download the new package (step 2) and install it with `sudo dpkg -i`. A running
  service restarts and continues the same session.
- Remove the program, keep the data: `sudo dpkg -r linkwatch`
- Remove everything, including `/etc/linkwatch`: `sudo dpkg -P linkwatch`.
  The data in `/var/lib/linkwatch` stays. Delete it yourself if you do not need it.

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
| Web UI does not open from the phone | Set `listen = "0.0.0.0:8080"` and `token`, then `sudo systemctl restart linkwatch` |
| `cannot read config ... Permission denied` | Use `sudo`: the configuration holds the token and only root and the `linkwatch` group can read it |
