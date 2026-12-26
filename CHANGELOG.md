# Changelog

All notable changes to `linkwatch` are documented in this file.

## [Unreleased]

### Added

- **The session has what the router says over UPnP (task 0687):** the new event `router_facts` has NAT, the kind of the connection, the count of port rules, the IPv6 firewall and the restart number, or the cause why a value is absent. The event `public_addr` has the new source `upnp`: the class and the salted hash of the outside address, never the address. Only with `router.enabled`; linkwatch only reads. The values are always of the one router that answered. Guests and evidence bundles get only the path. A state word or a model name of the router with an address in it (IPv4, IPv6, MAC) is not stored. The description of the router is checked before use. No report uses these values yet.
- **The session says why a WAN rate of the router is absent (task 0833):** the new optional field `no_rate` of a router record has one cause for each absent rate, for example `host_slept`, `slow_answer` or `zero_total`. A sleep of the computer is never stored as a fault of the router. Guests and the evidence bundle get the codes too. An older session has no cause.
- **The rules of the new CVE check (task 0618), not in use yet:** pure code decides for each CVE if it affects the firmware of the router: affected, not affected or unknown, with a reason. Unknown is the default, and one unknown CVE stops the green result. It knows MikroTik RouterOS, OpenWrt and TP-Link Archer. The CVE card and `POST /api/router/cve` still use the old lookup; tasks 0619 to 0621 connect the new rules.
- **The data of the new CVE check (task 0619), not in use yet:** the code reads the complete CVE records of a product from NVD and the CISA list of CVEs that are used in attacks, and keeps them for 24 hours in `<data_dir>/cve/`. A request holds only the product name (for Archer also the model), never the firmware or a fact of your home. A short, cut or late answer gives "incomplete", never a green result, and it does not replace complete saved records. A host without Internet can use a bundle file. Task 0620 connects this to the page.
- **The Markdown report and the support pack show the measured speed (task 0200):** one line for each path with speed tests has the median download speed and the number of tests, for example `eth0: download speed 110.0 Mbit/s (median of 3 speed tests)`. Failed tests do not count; a path without a test has no line. A pack of more than one session names the point. The web report shows the same line.
- **The reports say when the router did not answer our probes (task 0525):** some routers drop ICMP. For a path whose router answered no probe, or fewer than half of them while the internet answered, the Markdown report, the support pack and the web report have one limit line: the router layer of this path is not measured. It needs at least 5 probes. The ticket text of a pack has one line for all such paths; the attachments name each one. The headline of a session without an outage then says this too (code `gateway_silent`), not "cleanly" or "healthy". It is a limit, not a fault: no verdict and no count changes. JSON: `session_blinds[].by` has the new value `gateway_silent`.
- **Sign in on the measuring computer without the token (task 0567, ADR 0021):** `sudo linkwatch web open` shows a link for a browser on this computer. It works once, for 60 seconds. The command starts no browser, and no log has the code. This browser has host rights: it can give full access and end every sign-in. Its sign-in works only on this computer. At most 4 browsers have it; a 5th one replaces the one with the oldest use. The sign-in page shows this command first when you open it on the computer at a loopback address (English and Ukrainian). New routes: `POST /api/host/link` (only the owner token as Bearer from the computer itself) and `GET /open`.
- **Approve a browser by the first 4 characters of its code, or refuse it (task 0568):** `sudo linkwatch web approve k7mq` works as the whole code does. Codes that wait at the same time differ in these characters. New in the API for the coming access page: `POST /api/pair/match` shows the waiting browser of a code, and `POST /api/pair/reject` refuses it. A refused browser reads this on its page (English, Ukrainian). Its address gets no new code for 10 minutes; the token form still works. Not blocked: a loopback address of the measuring computer, and the address of it that the client connects to. A proxy in a container has an address of its own and can be blocked.
- **The page "Access" in the web UI (task 0569, ADR 0021):** open it from the ⋯ menu, or at `#access`. It shows the devices that wait for an approval. You type the first 4 characters of the code from the new device, the page shows which device has this code, and only then "Let in" works. The page never gets a code from the service. "Reject" refuses a device; its address cannot ask again for 10 minutes (an address of the measuring computer is not blocked, and the page says so). Below is the list of the devices with access, with the last use and "Revoke"; a row names the devices that lose their access together with it. On the measuring computer (`sudo linkwatch web open`) the page also has the choice "Full access", "Revoke all" (it asks once; this computer stays signed in) and "End old sign-ins". Another device with full access lets devices in for viewing only, revokes view-only devices and signs itself out. A view-only device has no menu entry and no list. English and Ukrainian. API: `GET /api/credentials` has the new field `own` for the key of the browser that asks, and the answer of `POST /api/pair/reject` has `blocked`.
- **An app menu entry that opens the web UI (task 0574):** the `.deb` and the `.rpm` install `linkwatch.desktop`. It opens `http://127.0.0.1:8080/` with `xdg-open`, needs no rights and holds no token. The packages have no new dependency; without `xdg-open` the entry is hidden. Limit: with another `[web] listen` port, make your own bookmark. `deploy/install.sh` does not install the entry.

- **More measurement while the Wi-Fi channel is busy (task 0558):** when the channel load stays at 20 % or more for 10 s, one extra scan starts and the survey is read every second until the load is below 10 % for 10 s, at most 30 minutes. Extra scans of a path are at least 15 minutes apart (also from the first reading of the path), and a channel that is always busy gets one. The ticks of the scan have `scan_active`, so they are no evidence (ADR 0010). The 1 s readings are `survey` records with the channel in use only; the `channel_load` records keep their period, so a busy time does not move the medians of the report. The `scan` record, `/api/scan` and the evidence bundle say why the scan ran: `reason: "busy_channel"` (optional; old sessions read as before). Any two scans of linkwatch on a path start at least 60 s apart (half of `scan_s` when that is shorter). A loss of the link or another channel ends the 1 s readings at once. `scan_s = 0` turns the extra scans off too. A speed test goes first. The load of a speed test or of a scan is no busy channel.

- **An `.rpm` package beside the `.deb` (task 0406):** `packaging/build-rpm.sh` makes `linkwatch_<version>.<x86_64|aarch64>.rpm` with the files, unit and sysctl file of the `.deb`. An upgrade keeps an edited configuration; a removal keeps the recorded data and the web token, and a later install puts the edited configuration back. Both packages now take their files from `packaging/stage.sh`. A user that the `.deb` makes with `useradd` (a system without `adduser`) has the home `/var/lib/linkwatch`. The releases have the `.rpm` for both CPU types, with its line in `SHA256SUMS.txt`; a release stops when one of the packages is missing (task 0582). Limits: tested in containers only; the packages are not signed.
- **The scan record holds the load that an access point announces (task 0557):** a network of a scan record and of `/api/scan` has two new optional fields from the BSS Load element of 802.11: `bss_load_stations` (clients) and `bss_load_util_255` (channel utilisation, 255 is 100 %). An access point that sends no such element, or one of a wrong length, has no field, not 0. The Wi-Fi link card shows the two values for our own access point, and says when the adapter reports no noise floor (task 0561). Old sessions read as before. The evidence bundle keeps the two fields (task 0561).
- **The exported report JSON has the coverage limits (task 0599):** `linkwatch analyze --json` and the report export of the web UI have a new field `coverage_limits`: the limits that apply to this report (one measured path, 30 days or longer), as the Markdown report and the support pack say them. The list is empty when none applies.

- **Home mode (task 0571):** `sudo linkwatch web home` shows the networks of now and if this computer is at home. `sudo linkwatch web home on` makes the network of now your home; it shows the router and the Wi-Fi name and asks for `yes` (`--yes` does not ask). It also confirms a new router. `sudo linkwatch web home off` turns the mode off. At home, the first use of a sign-in on a day moves its end to 90 days from then, so linkwatch does not ask again for a device that you already let in. Not at home, the end stays, and a phone cannot let another device in for viewing: only the measuring computer can, and the access page says so. Home mode lets nobody in: a device without a sign-in gets the same answers as before. A Wi-Fi without a password cannot be a home; the command says why a network cannot be one, also a permanent neighbour entry of the router. New routes: `GET /api/home` (a view-only device gets the state only; a request without a sign-in gets 401, also with `view = "open"`) and `POST /api/home`. "Revoke all" ends the choice "full access for everyone" (task 0576, below). After a failed read of the record, the service reads it again at its next look.
- **Full access for everyone at home (task 0576):** `sudo linkwatch web home everyone on` gives each device on your home network full access without a sign-in. It is off until you turn it on; it shows the network and who gets in, and asks for `yes` (`--yes` does not ask). `sudo linkwatch web home everyone off` ends it. **Limits:** "each device" is also a guest, a TV, a camera and a device that you revoked, and a proxy or a VPN box on another device of the network can let its users outside in too. A device without a sign-in cannot see, approve or revoke devices, can probe only the router of the home network, and gets no key: when the choice ends, an open live view closes within 1 s and the next request gets the sign-in page. Home mode off, `web home on` (also for the same network), "Revoke all" and a new web token end the choice. Each fact that linkwatch does not know means "no access": the router, the password of the Wi-Fi, each interface in the same address range, the route back to the device. `web home` and `linkwatch check` say when it is on. When "Revoke all" cannot save the end of the choice, the page and the command say it. `GET /api/home` has the new fields `everyone` and `details.saved.seen`; `POST /api/home` takes `{"everyone": true, "seen": "..."}` and `{"everyone": false}`; `POST /api/credentials/revoke` answers `everyone_stays`. Not tested on a real host yet (task 0601).
- **Home mode in the web UI (task 0572):** the "Now" view on the measuring computer asks "Is this your home network?". The confirmation shows the network that is saved. After "No" it does not ask about this network again. A mark in the top bar ("Home", "Not home", "Router changed") opens the card "Home mode"; the menu ⋯ opens it too. "Turn off" is there on each device with full access; "Turn on", a new router and the choice "Full access for everyone on the home network" are only on the measuring computer. While everyone has full access, every page says "Home · open to all" (a narrow page on the measuring computer says "Not home", "Router changed" or "Home: not known" while this is so), and the page "Access" says that a revoked device still gets in. When access without a sign-in stops, an open page tries again for 30 seconds before it shows the sign-in page. On a phone a long verdict in the top bar can take two lines. English and Ukrainian.
- **At home a new measurement starts after 5 s, with "Cancel" (task 0573):** in the home network the web UI does not ask "This closes the session …" any more. You choose the point and press "Start"; the service waits 5 s and then starts the new session, also when the page is closed or the phone sleeps. Each browser with full access shows the time and can cancel; the running session then goes on. At the end of the 5 s the service checks again that the browser that asked still has access and is at home; if not, nothing starts. If the start fails, or gives no answer in 60 s, each page with full access says it. Not at home the question stays. API: `POST /api/control/session` takes `"undo": true` (202, or 409 when not at home); without it the new session starts at once, as before, but the answer is 409 while another one waits or starts. New: `POST /api/control/cancel`, and `undo` in `GET /api/control` for browsers with full access only. The limit of 10 s between two new measurements counts from the start; a cancelled one does not count. Limit: a restart of the service drops a measurement that waits.
- **The base of home mode (task 0570):** the service knows if a path is your home network: the MAC of the router and, on Wi-Fi, the name of the network. It is off until you turn it on (task 0571). The record is `web-home.toml` in the data directory (mode 0600). A record that is not valid turns home mode off, with one warning in the journal and a `WARN` of `linkwatch check`; no line shows the network name or the MAC. The support pack does not read the file.

- **The session says which adapter measured (task 0662):** `meta.json` has a new optional list `adapters`: for each path the driver, bus type, vendor and device number, antenna count, driver version and kernel, with the time of the read. An adapter that is changed during a session adds an entry, and each run adds one for each path, so the list shows which run confirmed the adapter; a path keeps at most 64 (task 0698). No serial number and no MAC of the adapter is read. A session without the list means "adapter not known". Guests do not get the kernel and the driver version; the support pack has none of it. No conclusion uses it yet.
- **The session format can say which signals a platform gives (task 0626, ADR 0024):** `meta.json` has a new optional field `signals`, and there is a new event kind `signals`: the platform, the given signals and the missing signals with a reason. It is the first step for macOS and Windows: a signal that nobody reads must read as unknown, not as "it did not happen". No version writes them yet, and no report reads them, so no session and no result changes. A session without the field has the full Linux set.
- **Each echo probe records how long this computer itself took (task 0641):** on Linux the kernel gives the time when an echo enters the queue of the interface and the time when the reply arrives. The new optional field `host_ms` of a sample and of the live API is the part of `rtt_ms` before the first and after the second time. It is absent when the kernel gives no time stamp; that is "not measured", not 0. No report and no verdict reads it yet, and `rtt_ms` does not change. Old sessions read as before.
- **The evidence bundle says when another program scanned, how IPv6 was, and what was not seen (task 0751):** a sample line has the new optional fields `scan_external` (another program scanned in this second) and `state6` (the IPv6 state of the path). A link has `ipv6: "self"` and `gateway6: "gateway"` when there was an address or a gateway, and `ipv6_dad_failed`; no address is in the bundle. A counters line has `not_seen`: the sources that this read could not see, as codes. An absent field means "not known". An absent `not_seen` means that each source was seen; in a bundle from an older version it means "not known". Old bundles read as before and do not get the fields.
- **The session says what was not read (task 0667):** a new event `reader_state` says for the router poll, the STUN request, the Wi-Fi station, survey and scan, and the DNS server list if the reader is on, off by config, not on this system or failed, and why. An older session has no such event: that means "not read". It counts the DNS servers that no probe asks (IPv6, or another port than 53), without an address. New optional fields: the raw byte totals of the router and a mark when it set them back (not for guests, not in the evidence bundle: only the mark), and the clock offset and its largest error from `chrony`. No finding uses them yet.
- **The session keeps what the Linux kernel says about the Wi-Fi link (task 0649):** a new event `radio_notice` holds the notices "no beacon" and "no acknowledgement", with the count of lost frames and no address. It is a symptom: it does not say which side of the link failed. Some drivers never send them, so a session without such an event says "not known", not "no loss"; the reader `wifi_notices` of `reader_state` says if the source was open. A burst is limited and the rest is counted. No finding uses the event yet.
- **The session says who refused an echo, and which answers came late (task 0668):** on Linux the result of an echo to the router and to the ISP hop has the new optional field `refused`: the role of the sender (`own`, `gateway`, `isp_hop`, `private`, `public`, `other`) and the ICMP type and code. The new event `late_reply` holds an answer that came up to 3 s after the time limit: the packet was late, not lost. The new event `reply_ttl` (Linux) says that the TTL of the answers of a target changed. The counters line has the new optional counts `echo_wrong_token` and `echo_late_unwatched`. No address is stored, and the result of each probe is the same as before. Collected only: no report uses them yet.
- **What the kernel counted on our own connections (task 0642):** on Linux 5.4 or newer a speed test has the new optional field `tcp`: the smallest round trip, the round trip under load, the data segments and how many of them came out of order, the segment size and the path MTU. The TCP probes now have `host_ms`, the part of the connect time that this computer itself took. An absent field means "not read", never 0. There is no value for retransmissions of a download: this computer cannot see them. Guests do not get `tcp`. No report and no verdict reads the fields yet.
- **The session says if an adapter stopped sending (task 0650):** on Linux the counters line of each path has the new optional field `tx_watchdog`: how often the kernel found a transmit queue that was stopped for too long (the transmit watchdog of the driver). The first value is stored too, and a value without a growth says why. A 0 is marked "not known", because a driver without a watchdog gives the same 0. The event `reader_state` has the new reader `tx_watchdog`. Collected only: no report uses it yet, and guests do not get the total.
- **Small values of the Linux host and codes of wpa_supplicant (task 0677):** the counters line has new optional fields: how often a CPU stopped its receive work with packets left (`softnet_time_squeeze`), the time in which all tasks waited (PSI `full`), and six IPv6 error counters. A new manager event `connect_status` has the status code of a Wi-Fi authentication or association and the time of a roam. An absent value means "not read", never 0; the standard service may not read wpa_supplicant on Debian. Collected only: no report uses them yet.
- **The session keeps more of what the Wi-Fi driver says about the link (task 0685):** on Linux the station line has new optional fields: frames, bytes and airtime in each direction, the received rate, the average signal per antenna, of the acknowledgements and of the beacons, WMM, protected management frames, slot time, DTIM period, and the counts per priority class. The survey line has the busy time of the second half of a wider channel, the time of the own network and the time in scans; `channel_load` has the first two as shares. No new request to the driver. A field that the driver does not give is absent, never 0. No finding uses them yet. The counts per class are also absent when the driver sends frames past them (transmit offload), and while too few frames were sent to know this. With such a driver the first lines after an association can, rarely, have counts that are too low, also 0: compare them with later lines of the same association. A guest and the evidence bundle get no new total; the bundle has the two signal values and the two shares.
- **What the Linux host did (task 0684):** the counters line has new optional fields: the load of the busiest CPU, the shares of interrupts, soft interrupts, disk wait and stolen time, the network soft interrupts, the interrupts of each measured adapter, and the CPU time, CPU wait and memory of linkwatch itself. Each 60 s it has the clock rule and the deepest sleep of the CPUs, the swap, and the waiting time and errors of the disk with the session. One line of a run says if this is a virtual machine. A value that was not read is named in `not_seen`, never 0. Collected only: no report uses them yet.
- **Packet counters of the Linux host (task 0683):** the counters line has new optional fields: the IP, ICMP, UDP and TCP counters of the kernel (also the TCP segments that were sent, the base of `tcp_retrans`), and the packets sent and the multicast packets received of each path. Each 60 s it has the sockets in use, the table of connections of the firewall and the count of multicast groups, without an address. One line of a run has the TCP settings. A value that was not read is named in `not_seen`, never 0. Collected only: no report uses them yet.
- **The packet counters take no space on a system without them (task 0848):** macOS and Windows do not name them in `not_seen` of each line any more (about 6.6 MB in a day before compression); the event `reader_state` says `not_built` one time for each run. The descriptions now say that `tcp_in_segs` counts joined packets and `tcp_out_segs` counts segments, so a share of the two is not a loss.

### Changed

- **The support report for the provider and the landlord hides more by default (task 0763):** without `--redact` (or `redact` in the API, or a choice in the web dialog) the level is now `strict`, not `standard`: no IP address, no Wi-Fi name, no name of the computer or of a point. For `admin` it stays `standard`. `--redact standard` gives the old report. `strict` now also hides the point names in the findings of a comparison, and the Wi-Fi and point names in notes; the file name of a strict download has the time of the session, not its point.
- **Each command reads the configuration of the service (task 0758):** without `--config` and `LINKWATCH_CONFIG`, each command now reads `/etc/linkwatch/linkwatch.toml` when it exists; before, only `level` and `mark` did, so `sudo linkwatch check --alert-test` sent no push. When you may not read the file, the command stops, names the file and says to use `sudo`; a report on a session folder that you name, or with `--data-dir`, goes on with a note, and a wrong absolute path is "session not found". `linkwatch run` says on its first line which file it uses. An error in this file now ends `level` and `mark` with exit code 2, as each other command (before: 1).
- **The web UI starts without a restart when its port is free again (tasks 0846, 0849):** when another program holds the port, or the address of `[web] listen` is not on the computer yet, the service tries again after 2 s, then at most 60 s apart. The journal has one line for each cause, not one for each try, and the measurement does not wait. The line names the port, not the address. After another error, for example no permission, the service does not try again and says so. The text of the `web` commands points to this journal line, and it names no `systemctl` step where systemd does not run. When the service closes the connection after a request, the command says that a change can be done already.
- **A `web` command says why the service does not answer (task 0830):** when nothing listens, `linkwatch web open`, `approve`, `devices`, `guests`, `revoke`, `home` and `token` have one text with both causes, the service is stopped or its port was busy at its start, and the step for each. `systemctl start` now returns when the web server listens or gave up, after at most 5 s, so a command directly after it finds the server. The measurement does not wait.
- **An internal error of the web UI does not fill the journal (task 0843):** the journal has one line for each route and cause in 10 minutes; the next line of this cause has the count of the lines that were left out. One answer of the web API changes: after a panic in the service, the 500 answer to the owner says that there was a panic, without its message. The journal has the message.
- **A guest does not see the names of your places (task 0840):** each reader that is not the owner gets a neutral id in place of the name of a building, unit, room or point (`building-1/unit-1/room-2`, `place-1`), no session label, and a session id without the point (`20260301T120000Z`; when two or more sessions started in the same second, each gets a random suffix, which can change when the service starts again). It holds for each API answer, the live stream, the exports and their file names. A link that the owner copies with a stored session id does not open for a guest. A guest also reads "internal error" in place of the cause of a server error; the journal of the service has the cause, without the name of a place. Some names can stay in free text (`docs/LIMITS.md`). The owner sees everything as before.
- **A system whose network interfaces linkwatch cannot read says so (task 0627):** on macOS and Windows, `linkwatch check` said "no network interface to monitor yet" and `linkwatch web token` said "No home network IPv4 address found", but nobody had looked. Both now say that the interfaces cannot be read, and `check` says that this build cannot measure there yet. `linkwatch calibrate` gives a warning; before, it wrote a result with no interface and said nothing. An interface whose kind (Wi-Fi or Ethernet) the system does not give is not measured, and one line names it. Linux with a readable `/sys/class/net` gives the same result as before.
- **A Wi-Fi channel that is much busier than usual is named, and it blames no router and no line (task 0636, ADR 0025):** before, only a channel at 70 % or more was a reason. Now the report compares the channel with its usual level in the session. When it was busy 20 % or more and at least twice the usual level, for 5 minutes or longer, with little traffic of this computer, an outage in this time says "The Wi-Fi channel was much busier than usual: 22%, and 0.1% is usual. It is a likely reason." With one Wi-Fi path and no proof beyond the router such an outage is now "could not be attributed" and no network incident. A new finding gives the time, both busy shares and the failed share in and out of it, and says when the signal was weaker too. A session without channel readings has the same report as before; with less than 30 minutes of them there is no usual level, and only the limit of 70 % holds. When a part of the load can be this computer, the channel is no reason, but the outage still blames neither the router nor the line. When a cable failed in the same outage, the channel is no reason. On a busy channel (also at 70 % or more) two more things are no longer proof against the router or the line: a second Wi-Fi path that failed on a busy channel too, when the router did not answer it, and a lost Wi-Fi link that only timed out.
- **A role in the configuration makes no path on macOS and Windows (task 0628):** this build cannot read a link there. An interface with a role in `[[interfaces]]` was measured as a path that is always down. Now it is no path, and `linkwatch run` and `linkwatch check` say that the interfaces cannot be read. Linux does not change.
- **A path whose state could not be read is not healthy and not "never had link" (task 0628):** when no path has a measured tick, and one had ticks without a probe result, the headline was "Monitoring a single path cleanly" or "All monitored paths are healthy". Now it says that no path was measured, because the state of one or more paths could not be read (`nothing_read`). Under 5 % measured time it says that almost nothing was measured (`little_read`). The session list gives such a session no "All OK". Such a path has the new finding `f_not_read` in place of `f_never_link` or `f_no_addr`. **This changes Linux sessions too:** a path with link that has only ticks without a probe result got the healthy headline.
- **A tick without a probe result is not good time in more counts (task 0628):** a tick with link and no result was never in the availability. On Linux it changes these values of a session that has such ticks: the hour rows and the band rows do not count it; the counts of our own traffic do not count it; it does not end an outage, so the start of the outage does not move; a path that has only such ticks during an outage is not compared with the failing path. Sessions without such ticks do not change.
- **The log says why wpa_supplicant or iwd is not read, and the guide has the choice (task 0534):** on Debian these programs answer only root and the group `netdev`. linkwatch is not in this group, and no install or update adds it, because a member can become root on a system without the wpa_supplicant correction (Debian bug 1148985; Debian 12 had none on 2026-12-22). The log of the service gives the reason, one time until the program is read again, also when linkwatch started before the program. It names the part of `docs/INSTALL.md` with the risk, the check and the commands. Without the group only the reason codes of a Wi-Fi disconnect and the iwd state are missing; no report uses them yet.
- **The router readings of a long session need no more memory than those of a week (task 0615):** the analysis keeps the rates as counts per value, the reboots and the times with the WAN down, in place of each reading (about 2 MB per day, calculated). Reboots, WAN-down readings and the findings about them do not change. The median and the 95th percentile of the WAN rates of a long session are at most 0.4 % away from the exact ones; with up to 4096 different values (17 hours of polls every 15 s) they are exact.
- **The RTTs of a long session need no more memory than those of a week (task 0238, ADR 0022):** the analysis keeps counts per value in place of each RTT, at most 36 KiB per list, for any session length. A median or a percentile of a long session is at most 0.4 % away from the exact one; with up to 4096 different RTTs in a list (more than one hour of 1 s ticks) it is exact. The Wi-Fi readings and the minute medians still grow with the session, so the limit of about 30 days without retention stays.
- **The sign-in page shows the QR code only after a button (task 0569):** the text now names the page "Access" on the measuring computer first, then the command.
- **The `isp` and `landlord` packs do not list the temperature and the data retention of the measuring host (task 0525):** the `admin` pack, the Markdown report and the web report keep these notes. A note that limits a result (clock, power save, CPU, excluded incidents) stays in every pack.
- **`compare` and a pack of more than one session take the same path of a session as the report and a pack of one session (task 0296):** the path with the lowest availability, not always the Wi-Fi path. When paths are equal, it is the Wi-Fi path, now also in the report of the web UI and in a pack of one session. The signal and the retry rate of a row are always those of the Wi-Fi path, so a weak signal stays visible beside a worse cable.
- **An encrypted Wi-Fi network without a password has the label `OWE` (task 0570):** a scan called it `WPA2`. The label of each other network does not change.
- **Each browser has its own sign-in; one lost phone can be signed out alone (task 0566, ADR 0021):** the token form, `?token=`, the QR code of `web token --qr` and an approval with full access give the browser a new key for 90 days. No cookie holds the web token now. `sudo linkwatch web devices` lists every device (new; `web guests` still lists the view-only ones), and `sudo linkwatch web revoke <name>` ends any of them: the next request gets the sign-in page, an open live view stops within 1 second, and the view-only devices that it approved end too. `sudo linkwatch web revoke --all` ends all devices and all older sign-ins; browsers on the computer itself (`web open`, task 0567) stay signed in. A device with full access can end view-only devices and its own sign-in only; another device, or all, only from the computer. **A browser that is signed in now** gets its own key when it opens the UI, without a question, until 90 days after the update; before that its page must load again to approve another browser. No sign-in ends by its age before the clock is synchronized. `GET /api/credentials` lists every kind and has `expires`, `last_used`, `label` and `approved_by`; `POST /api/credentials/revoke` also takes `{"old_sign_ins": true}`. The answer of `/api/pair/approve` always has the `name`. A key file that is not valid signs every browser out; the token still works on the computer. **Downgrade:** linkwatch 1.1.1 and older do not know the new cookies: each browser signs in again.
- **Only the measuring computer gives full access (task 0567, ADR 0021):** before, each browser with full access could give another one full access. Now it can approve a browser for view only; "Full access" on the Allow page and `"kind": "full"` in `POST /api/pair/approve` get 403 with the command to run. Full access comes from `sudo linkwatch web approve <code>`, or from a browser that signed in on the computer with `sudo linkwatch web open`. A program or a proxy on the computer has no right without such a sign-in. **For scripts:** each request that changes something and has a cookie now needs an `Origin` header of the same host and port, on every route (else 403); `Authorization: Bearer` needs none.
- **Only the command on the measuring computer gets pairing codes (task 0568, ADR 0021):** `GET /api/pair` gives every other owner an id, the browser, the address, the path and the age of each waiting browser, and no code. The page does not get the codes: a person must read one from the new browser.
- **An old sign-in cannot fill the list of devices (task 0567):** a client that sends an old cookie and keeps no new one got a new key at each page load. At most 12 keys now come from old cookies; above that the old cookie works on without a key of its own.
- **The TLS crypto of the CVE lookup and the alerts is `ring` (task 0495, ADR 0019):** it replaces `rustls-rustcrypto`, a pre-release without an audit. The certificate and host name checks do not change. To build linkwatch with `cve` or `alerts` (the default) you now need a C compiler; a static amd64 build needs `CC_x86_64_unknown_linux_musl=gcc`, a static arm64 build needs `CC_aarch64_unknown_linux_musl=clang` (ADR 0019). `--no-default-features` needs none.
- **The key file of the web UI has a new format (task 0565, ADR 0021):** `web-guests.toml` in the data directory is now `version = 2`. It has an end date for each key and can hold the kinds `host`, `full` and `view`. This version reads versions 1 and 2 and writes version 2. A guest of a version 1 file stays a view-only guest and gets an end date of 90 days from the first start with a synchronized clock; the file is written again at that time or at the first change. An unknown version, kind or key makes the whole file bad: no browser is signed in, the token still works on the computer, and the reason shows no value of the file. At most 36 devices (before: 20 guests). **Downgrade:** linkwatch 1.1.1 and older call a version 2 file bad. Then no guest has access until `sudo linkwatch web revoke --all` and new approvals; the owner keeps access.
- **`compare` does not list the short edges of an outage that a clean point saw too (task 0599):** a busy or faulty measuring point and a clean point that fail together start and end a few seconds apart, and each difference was a row of 2 or 3 s "not confirmed by a clean observer". What a clean failure leaves of such an outage is now a row only when it is 10 s or longer. A short outage of the busy point alone stays in the list when at least the clock tolerance (2 s) is between it and a failure of the clean point.
- **`summary.json` names the same path as the report when two paths have equal availability (task 0599):** the Wi-Fi path. Before, it was the first name, so the measured share could be the one of the cable.
- **CI for contributors is faster and checks more:** the device CI builds the tests incrementally, the longest tests start first, and the UI check no longer waits 15 s for old timers. New checks: shellcheck of every shell script, a compile check of the workspace and its tests for macOS and Windows (GitHub and the device CI; `lw-tls` and the features `cve` and `alerts` are not covered), an `.rpm` built and checked from the real binary on each push, and a limit of 5 minutes for a test that hangs. The image of the device CI has the two targets and the rpm tools, so a full run there skips no check (task 0611). Each tool archive in the image has a fixed version and a SHA-256. `scripts/ci.sh` stops when its copy of the tree is not complete; before, the checks ran on the part that was copied. Each stage prints its time. No check was removed. `cargo deny` checks the dependencies for macOS and Windows too, not only for Linux (task 0591).
- **Docs: the CVE analyzer spec is revised (task 0282); no product change:** `docs/CVE-ANALYZER.md` answers the seven must findings of the second-family review, with checks against real NVD data. Unknown is the default, and "not affected" needs one of two listed proofs. An unknown CVE never gives a green card, a request holds only fixed product words (and the model of a TP-Link Archer), and the advised version is checked against every CVE. The mockup shows the unknown, offline, old data and two-products cards. The planned API change only adds fields.

### Fixed

- **A damaged `.gz` of a day no longer costs the good day file beside it (task 0802):** when a day had a cut or changed `.gz` and a good plain file, the next start put the good lines behind the damage and deleted the plain file: of 3600 readable lines 1792 stayed. Now the plain file goes only after the new `.gz` was read back and has every readable line of both files, each one time. The journal says what was dropped of the damaged file.
- **A Wi-Fi status code does not make the next manager event late (task 0845):** the reader asks the D-Bus system bus who sent a signal. When the interface name for a waiting `connect_status` came during this question, the question started again, and the event behind it was late. Now the question goes on.
- **The scans of other programs are seen again after a reload of the Wi-Fi driver (task 0825):** the kernel then sends no more scan events to a socket that was open, and says no error, so each later second said "no other program scanned". linkwatch now sees the new interface index and opens the source again, also when many messages come. The seconds between have no `scan_external` ("not known"). For 17 to 17.5 s after each open of the source, also at the start of a session, "no other program scanned" is not known, because a scan can have started before the open; a scan of another program that starts after the open is marked at once. A scan that runs across the open loses its mark (`scan_active`). Our own scan that starts after the open keeps its mark while it runs. The same socket reads for signal, survey and own scans also work again, and a source that does not open at the start is tried each minute.
- **The first second after a reload of the Wi-Fi driver does not say "no other program scanned" (task 0841):** linkwatch sees a new interface index up to 500 ms after the reload, and one or two seconds that ended before had `scan_external: false` although nobody listened. They now have no `scan_external` ("not known"). A scan of another program that was heard before the reload keeps its mark. Our own scan just after the source of the scan events was opened now has `scan_active` in each second, also after 6 s; `scan_external` stays "not known".
- **A clock change does not make a stored duration false (task 0827):** when the time service moved the clock, the duration of the state or verdict before a change (`prev_duration_s`) could be an hour too long or negative. These durations, the coverage in `summary.json` and the gap of a restart of the service (`gap_s`) now use a clock that nobody changes and that counts the sleep. When a gap cannot be known, it is absent.
- **The WAN rates of the router are correct after the computer slept (task 0824):** the time of the sleep was missing, so 1 GB in a night could be stored as 133 Mbit/s. The rate now has the real time, or it is absent when that time is longer than 300 s or not certain. New optional fields of a router record: the packet totals `wan_rx_pkts` and `wan_tx_pkts`, not for guests and not in an evidence bundle.
- **No false WAN rate of the router after its counters were cleared or after a slow answer (task 0826):** a 32-bit total that went back was always read as an overflow, so 3 GB and then 5000 bytes gave 691 Mbit/s. The rate is now absent, except when another total proves the overflow. The time of a rate goes from answer to answer. A total whose answer took more than a fifth of that time gives no rate, so a slow poll changes a rate by at most 20 % when the router reads its counters during the request; a router that caches them has a larger error.
- **No false WAN rate and no false reset mark when the router answers 0 one time (task 0829):** some routers answer 0 when they cannot read a counter, so 3 GB, 0 and 3.001 GB gave 1600 Mbit/s. A total of 0 now gives no rate, also in the next poll, and the reset mark compares over it (a counter that was never above 0 has the rate 0). A router that really started at 0 has a rate again from its second total above 0.
- **Many events do not hide a host alert from the canary mark (task 0753):** the mark in the "Now" view, in the outage alert and in the evidence bundles read the host alerts from the last 2000 events of all kinds. After 2000 newer events the alert was gone: the mark could call the measuring computer healthy, and the alert and the bundle could blame the network. Now all of them read one separate list in memory with the times of the host alerts (at most 1024 times, 12 KiB). The event list of the web UI and the API does not change.
- **A short outage of one path does not name the layer of a much longer one (task 0819, ADR 0027):** when the monitor started in a router hang of 297 s on the cable, and the Wi-Fi then failed for 3 s with a router answer in each second, the result was a fault beyond the router, high. Now the router answers of a path must cover at least 75 % of the longest outage, live and in reports; else the result is "the router or the connection behind it", medium. A line outage that the second path notices some seconds later keeps its layer and confidence; live, the layer comes when the answers cover the 75 % (with 5 s of delay, from 19 s). A shorter outage has no layer when the first path does not prove the router answers alone. Only a real answer of the ISP hop gives "the internet", also with one path: a path whose hop probe had no result now says "the line and the internet cannot be told apart". The sentences for this result, in the report, the live view and the advice, no longer say that the ISP hop was not seen or that nothing answered: the hop, and for a part of the time the internet, can have answered. They say that the answers of the ISP hop do not show whether the line or the internet failed.
- **Two weak paths together prove a line outage (task 0816, ADR 0027):** when the line failed and each path lost more than 5 % of the router replies in different seconds, the result was "the router or the connection behind it", medium. Now, in one second, a router answer on one failing path counts for each failing path behind the same router (same gateway address and subnet), live and in reports, so the result is the line again, high. A second in which no path has an answer still counts against the proof, and the path with the longest outage must have the proof: a short outage of one path proves nothing about a longer one. Only a real answer of the ISP hop says that the line works. One path alone does not change. The sentences now say "not every path proves alone that the router answered through the whole outage" and "no path proves that …".
- **Two failing paths say "the router was reached" only with proof that the router answered (task 0770, ADR 0027):** a router that hangs while its links stay up gave "All paths reached the router but failed beyond it" or "issue is on the access line", with high confidence, when the monitor started in the outage or when the router never answers ping. Now the result is the new verdict `router_or_beyond`: no path proves that the router answered through the whole outage, so the router and the connection behind it cannot be told apart; the confidence is medium, and the support pack asks the provider for nothing. An outage in which the router answered on every path (in 95 % of the ticks or more) keeps its layer, sentence and confidence. When not every path proves this alone, those that do name the layer, and a new sentence says so (`line_part`, `internet_part`, `upstream_part`). An answer of the ISP hop now counts as proof that the router forwards, also with one path. Stored files, also `summary.json`, keep a form that older versions read: they show `mixed`. The report JSON and the web API have the new value.
- **Configuration errors name the line, the key and a fixed text (task 0804):** an unknown key, a missing quote, a wrong type, a value that is not permitted and a value outside its limits have different texts, for example `line 12, key view: the value is not permitted; the permitted values are token, open`. An error of the validation has the file and the line too. The credentials file uses the same rule. A valid configuration gives the same result as before.
- **The site file, the alerts and the speed test use the same rule for errors (task 0815):** a wrong site file gives the file, the line, the key and a fixed text, for example `line 4, key kind: the value is not permitted; the permitted values are router, ap, …`. The ids of buildings, units, rooms and points stay in the texts; a wrong MAC address is named by its point and its key. An alert address that HTTPS cannot use is named by its key `alerts.webhook_url`, before a connection is made. The debug log names a failed speed test address by its position (`speed.urls[1]`). In the main configuration, `[[web]]` in place of `[web]` now says how to write the table, and an error gives a line only when the line is sure. A valid file gives the same result as before.
- **"Network match confirmed" only when each pair of sessions proves it (task 0700):** with a session that does not know the router MAC, `compare` and the support report now say that the sessions are probably from the same network, with the reason of the weakest pair (English and Ukrainian). Before, they said "confirmed" with the reason of the first pair. Two Wi-Fi networks or connections without a BSSID are also no longer taken as one access point: they stay two rows in the list, which shows such a row from the last scan only, and give no reconnect, channel change or driver restart. New security event `gateway_group_mac` (medium): the gateway answered ARP with a multicast or broadcast MAC. Before, linkwatch said nothing.
- **A placeholder MAC of the router is no network (task 0648):** macOS gives each program the constant `02:00:00:00:00:00` in place of the MAC. `compare` took two homes with it as the same network, and home mode could take it as the home router. Now this constant, all zero, a group address and an empty MAC are "not known": they never say "same network" or "another network", start no new session, give no `gateway_mac_change` alert and cannot be saved as the home.
- **`linkwatch level` and `linkwatch check` show the level after a restart (task 0638):** after an update of the package or `systemctl restart`, they said "not known, linkwatch is not running" while the service recorded. The restart continues the session, and the `summary.json` of the run before is still there. Now the events of the newest run decide: it runs until its own stop. `summary.json` does not change, so the web session list shows the same numbers as before.
- **An update of the package keeps a disabled service disabled (task 0597):** the `.deb` and the `.rpm` enabled `linkwatch.service` at each update, so a service that you disabled started at the next boot. Now only a first install and an install after a removal enable it. The lines after an install name the true state: for a masked service that does not run they show the `unmask` command, and for a masked service that runs they say that the old version still runs.
- **An install without a running systemd enables the service (task 0534):** in an image build or a chroot the package did not enable `linkwatch.service`, and no later update did it. Now it is enabled there too, and starts at the first boot. An update still changes nothing. When systemd does not read the new unit file, the install prints one line with the command and goes on; before, it failed.
- **The speed test has a working second server again (task 0634):** the second default address (`proof.ovh.net`) now redirects to HTTPS, which the test does not use, so there was no result when the first server did not answer. The new second address is `ping.online.net`. A configuration with its own `urls` does not change. A web page in place of the test file (for example the sign-in page of a public Wi-Fi) is now a failed test with the error `html_page`, and the next address is tried; before, the few bytes of the page gave a wrong speed. An own server that sends its test file as `text/html` now fails; send it as `application/octet-stream`.
- **`linkwatch check` does not call an absent error count 0 (task 0633):** on a cable path the line "nic errors" showed 0 and `ok` when the system gave no `rx_crc_errors`. Now an absent or unreadable count reads "not read", also for `rx_frame_errors` and `carrier_changes`, and without the CRC count the line is `info`, not `ok`. A count of 0 says that it does not prove a good cable, because some network cards do not count these errors. A count above 0 is a `WARN` as before. English and Ukrainian. API: no field and no type changes; the web page lists only `WARN` and `FAIL` lines, and in the text of such a line an absent count now reads "not read" in place of 0.
- **An update of the `.rpm` does not bring back a deleted sysctl file (task 0597):** you delete `/etc/sysctl.d/90-linkwatch.conf` to undo the kernel settings, but `rpm` wrote it again and the package applied it. The `.deb` never did.
- **An install works when the group `linkwatch` exists but the user does not (task 0597):** on a system where the package uses `useradd` (Fedora), and with `deploy/install.sh`, no user was made and the service could not start.
- **`compare` does not use a point as proof of a working network while that point failed too (task 0613):** when two points failed together and the outage of one had an unclear cause (a busy channel), or came from its host or from our own speed test, the comparison said "only A failed" and "local Wi-Fi", and the support pack changed the cause of A. Now the other point counts as "stayed online" only when it is proven up for at least 90 % of the outage (an estimate). A point that was up for less, but with one path (Wi-Fi or cable) that was up for more than 10 %, does not make a failure local; it still shows that the router and the line worked, so two other points that failed are "2 of 3", not a shared outage. The difference of the clocks does not count as such a time. A point that was down for all of it takes no part, as a point with a polluted observer. When only one point failed and no other one stayed up, the comparison shows no incident. A session that ended during the outage is no proof for the rest of it.
- **`compare` and the support pack do not use a path as proof for a time in which it measured nothing (task 0622):** a hole in the recording of less than 15 s, a tick without a result and a cable without a link beside active Wi-Fi counted as "up", so the comparison said "only A failed" because of a cable that was out. Now this time is not proven. When only A failed and the cable of B was out, there is no row. The support pack counts "the cable stayed up" by the same rule: the cable is itself proven up for at least 90 % of the Wi-Fi outage. So a cable without a link is no proof any more, and a host fault of 1 s on the cable does not remove the proof. One path that stayed up is enough to correct a cause that one path of another point named alone, also when the other path of its point failed. A cable that had its own network outage in the same incident corrects nothing. A point with slow ticks is proof only for an outage of at least one of its ticks: with a tick each 5 s it says nothing about an outage of 3 s. The text of a local outage says when a third point was up only for a part of it or proved nothing. The web page says "No incident that the comparison can judge" and what it needs, not "No incidents overlap in time": the outages can overlap when one point is unclear. The report JSON does not change.
- **`linkwatch mark` says "recorded" only for a mark that is in the event list (task 0607):** when the store lost the mark (a full queue, a full disk, a failed write), the command printed "mark recorded" with exit code 0. Now it fails with exit code 1 and the journal has a warning. A refused mark does not block the next one for 10 s. The command also looks for the mark in the event list itself, so an older service that is still running after an update cannot cause a false "recorded". Limit: the web UI answers when the store has the mark in its queue; a later write error is only in the journal, and a full queue shows "linkwatch is not running".
- **A mark keeps its evidence bundle when the session ends in the next minute (task 0607):** the bundle waited in a task of the session. A restart of this task, a split of the session or a stop lost it without a message. Now it waits in the store: the end of the session writes it with the data until then. A new session does not wait for this work. A stop waits at most 10 s; the next start writes the rest (task 0610). Limit: a crash or a power loss in this minute still loses the bundle, not the mark.
- **The evidence bundles of a closed session are not lost (task 0610):** a split or a switch closes a session, and its bundles are written in the background. When the process ended before that, no later start wrote them, and their index entries stayed `pending`. Now each start looks for such entries in the background, the newest sessions first, and writes the bundles. An entry that is older than 1 h after its window becomes `not_written` with `failed`. The measurement does not wait for this work. linkwatch builds one bundle at a time. Retention keeps the days that a waiting bundle of a closed session needs. When no session opens after a split, the service waits at most 10 s for the bundles, as at a stop. A temporary file that a killed run left in `evidence/` is removed in a session that opens again or has a `pending` entry. Limits: a start looks at the 50 newest sessions, then every 10 minutes at the 10 newest and 40 more; a bundle that a later start writes has no `live` part. The file formats do not change.
- **A Wi-Fi driver without a receive or transmit counter does not read as 0 % (task 0548):** `rx_pct` and `tx_pct` of a `channel_load` record are now absent when the driver does not give the counter, in the stored file and in the API. The report counts only known shares, the Wi-Fi card leaves an unknown one out, and the airtime finding has a text without the RX share. Old files load as before; versions up to 1.1.1 stored an unknown share as 0, so an old 0 can still mean "not known". Limit: 1.1.1 and older skip a line without a share as malformed, and a page that was open during the update must be reloaded.
- **The support pack says "unknown" for a clock state that nobody read (task 0548):** it said "NTP unsynchronised" also when the state was not known. The new warning code is `warn_ntp_unknown`. An unknown clock does not make the readiness `low`, but the pack cannot be `high`. A known "not synchronised" reads as before.
- **The support pack names the smallest tick of its sessions (task 0548):** it named the tick of the last session. A session that measured nothing does not count when another one did.
- **The session shows that recording stopped on a full disk (task 0598):** below `critical_free_bytes` the store wrote nothing, and only the log said so. The session now has the `disk_pressure` event `stopped` with its own time, the event of the end, and one `dropped_records` with the number of records that were not written. The time between the two events is the length of the stop. The event waits in memory until the disk has space, or until the close. `dropped_records` also counts the samples that `events_only` skips. Effect: `dropped_records` adds a line to the monitor gaps of the report, so a support pack of a session with such a time warns about monitor gaps and has the level "Low confidence / preliminary". Limit: see `docs/LIMITS.md`. No new event kind.
- **A failed write counts only the lines that are lost (task 0598):** a day file that failed counted every line since the last flush as lost, also the lines that were already in the file. A `dropped_records` event that cannot be written keeps its count for the next one.
- **A day file of a future day is compressed during the run (task 0598):** after the clock steps back, the file of the later day stayed plain until the next start. It is now compressed after the same hour of wait as the file of a past day.
- **The evidence bundle keeps the codes of a manager event (task 0598):** the line kept only its kind. It now has the source, the change, the role, the states and the reasons as known codes; an unknown word becomes `other`. The `error` of a path trace and of a PMTU probe comes from a fixed list too; before, the bundle copied the text.
- **The temporary file of the address salt is always new (task 0598):** it has a random name, mode 0600, and is never opened through a link. A file that a crash left does not block the next start.
- **A start keeps the temporary file of a compression when the lock gives an error (task 0598):** before, an error of the lock counted as "free". The file is removed when no other process holds the day file, or when the day file is not there.
- **An upgrade from 1.0.0 keeps the running session (task 0598):** 1.1.0 added the key `targets.stun`, so a session of 1.0.0 with the same settings ended at the upgrade and a new one started. A stored configuration without this key now counts as "no STUN server". A STUN server that is set at the upgrade still opens a new session.
- **More than 255 internet targets are no false outage (task 0598):** 256 targets that all answered were stored as 0 of 0. A sample now stores at most 255 of 255, and keeps "none", "some" and "all" as they are.
- **The public address of a path has the class of its own line (task 0598):** the class (`cgnat`, `public`) came from the one ISP hop of the run, which can be of another path. A Wi-Fi path behind a CGNAT beside a cable of another provider read `public`. Each path now looks for its own hop, once for each new public address, and only with `targets.stun`. `targets.isp_hop` counts only in a run with one path.
- **A path that flaps does not ask the STUN server more often (task 0598):** each recovery sent a request at once. A path now asks at most once in 5 minutes, and one server gets at most 12 requests of a path in an hour. A path that was down for longer is still asked at once. When the hour is full, a changed address is an event 5 minutes later.
- **`linkwatch check --alert-test` with a webhook that has no path shows a readable error** (0598). Before, each `/` in the error text became `<path>`.
- **`summary.json` has the last count of lost records** (0598). Before, the count was taken before the store closed: the records that a full disk or the last write lost at the stop were not in it.
- **The end of a full-disk time is not dropped when many disk events wait** (0598). The store holds at most 16 of its own events while the events file fails. When the file works again, they are written first.
- **A stop writes `summary.json` also while an old day file is compressed** (0598). Before, a rare stop waited up to 20 s, and systemd could end the process first. Now the last records of that file are counted as lost instead.
- **A signal of another local user stores no `manager` event** (0598). The match rules now name the sender, and linkwatch checks the unique bus name of the sender of each signal against the owner of the program name. A restart of the program is followed. While the bus does not say who owns the name, such a signal is in the lost count of the `gap`, and the bus is asked again after 10 s.
- **A network manager that does not answer gets a `not_seen` line** (`why`: `other`), and NetworkManager is no longer marked `permission` only because its bus policy refuses a Ping (0598). Before, each reply other than "access denied" counted as seen, also no answer at all.
- **A reconnect or a counter wrap is no longer recorded as a weak sign of a driver restart** (`driver_reset_soft`, 0598). A 32-bit wrap of `rx_packets`, a new interface index (it has its own `driver_reset`), and any Wi-Fi disconnect or link down between two polls give no sign.
- **A changed DHCP server is now seen on hosts with NetworkManager, dhclient and dhcpcd too, when its lease file states the server** (`rogue_gateway`, 0598), not only with systemd-networkd: the check uses the reader of the `dhcp_lease` events. Only a lease of the address that the interface has now counts, so an old lease file, or the file of the network before, is no change. A lease that states no server stays unknown.
- **Wrong tokens from the measuring computer no longer stop the `web` commands or a signed-in browser (task 0596):** a program or a proxy client that sent 10 wrong tokens closed the UI for each browser of the same address, and the commands with sudo, until the minute ended. Now the key of a browser is good during this wait, and the commands connect from a loopback address of their own. The owner token still waits, also the right one. Limit: with one IPv6 address in `[web] listen` the commands still wait.
- **A browser with its own sign-in could try owner tokens without a limit (tasks 0596, 0603):** a token beside a good key was compared, and a wrong one was not counted. Now a token in the URL or in `Authorization` beside a key with full access is not read: the answer is the same for a right and a wrong one, and a page still drops it from the URL. Beside a view-only key it is compared, and a wrong one counts. Changed for scripts: a request with the cookie of a full-access browser and the owner token as Bearer has the rights of the cookie only. Send the Bearer without the cookie.
- **A proxy that adds its own `Authorization: Bearer` does not lock out signed-in browsers (task 0603):** such a token does not count beside a key with full access. For other browsers behind the proxy it counts as one wrong token, not as one for each browser. Limit: when another client of the proxy sends 10 wrong tokens, browsers with view-only access wait too.
- **The limit of 10 wrong tokens in one minute is exact (task 0603):** requests at the same time could bring some more tries. The same token two times in one request is now one token; before, it was wrong also when it was right.
- **One request tests one owner token (task 0568):** a request with many `?token=` values, many cookies or a `?token=` beside a cookie tested all of them and counted as one wrong token, so the limit of 10 in one minute did not stop a guess loop. `POST /signin` also told by its answer whether a cookie held the token, without a count, and many open form requests could each bring one more try. Now a request with two different tokens in the URL and in `Authorization` gets no access, but a key with full access beside them still works. Beside one of them, a cookie with the token of an older version is not read; the key of a browser still works.
- **The refusal of an approval names the right reason (task 0568):** when a new `web open` replaced the sign-in that gave the approval, the journal line said "revoked". It now says that the approver is no longer signed in.
- **`web token` shows the address of a bridge (task 0523):** a host with its address on a bridge (`br0`) or another interface without hardware got "No interface has an IPv4 address now" and no QR code, while the UI answered. The list now has each interface that is up with an IPv4 address, except loopback and container or VPN interfaces (`docker*`, `br-` with the 12 hex digits of a Docker network, `veth*`, `tun*`, `wg*` and more). Physical interfaces come first, so the first address and the QR code of a plain host do not change. An interface of `[[interfaces]]` always counts. With no such address the text is "No home network IPv4 address found" (task 0604).
- **"Permission denied" is not "not found" (task 0524):** for a user who cannot read the data directory, `sessions` printed nothing with exit code 0, and `support-report` said that the directory does not exist. `sessions`, `analyze`, `compare`, `support-report` and `evidence` now print "permission denied: run with sudo, or as a member of the linkwatch group" and fail. Before, `evidence` with the path or the id of such a session said "no session" or "no bundle" (task 0604). In a current directory that the user may not search, an unknown session id is "session not found", and the text says that the current directory was not searched; `evidence` takes a bundle key there. A path (`name/`, `./name`, `.`) is "permission denied" there. A link to a session in a closed directory is "permission denied" too, not "not found" (task 0606).
- **`analyze ""` is not an empty report (task 0608):** `analyze`, `compare` and `support-report` took an empty argument, a path with `..` that is not there, and `.` in a current directory that the user may not search, as a path under the data directory. They printed an empty report with exit code 0. Such an argument is now "session not found" or "permission denied", with exit code 1. A session id, `id/`, `./id` and a path to a directory work as before. A path with `..` (`x/../<id>`, `../<name>`) is no longer looked for from the data directory, also for `evidence`.
- **`check` without an interface goes on (task 0524):** it printed `FAIL interfaces` and stopped. It now also prints the lines that need no interface (`icmp permission`, `data dir`, `clock`, `web token`, `web port` and more). It still fails.
- **`mark` says what the service did (task 0524):** it printed "mark sent" also when the service refused the mark or was stopped. It now waits at most 7 s and prints: recorded, merged with mark `<id>` (too soon after it), refused, or not running. The last two fail. A merged request fails too when the other mark is about 10 s or more from the asked moment (`--ago` of either command): no mark holds that time (task 0604). With a service of an older version it says that it does not know the result, and fails.
- **The `web` commands name the wrong-token wait (task 0567):** when too many wrong tokens came from this computer, `web approve`, `web devices`, `web guests` and `web revoke` said that another program holds the port. They now say how long to wait.
- **The package scripts say what is true (task 0526):** `dpkg -r` said that the sysctl file was removed, but it stays and applies at each boot until `dpkg -P`; each of the two now says what happens to the file. An install after `dpkg -r`, or an update of a stopped service, prints the next steps (check, start, web token); an update of a running service prints none, as before. When the system refuses the sysctl file (for example in a container), the install prints one line with the command and goes on.
- **A corrupt Wi-Fi bitrate in a kernel message costs only the bitrate (task 0532):** the signal and the counters of the station stay.
- **A scan trigger that the kernel refused leaves no mark in the scan listener (task 0593):** a scan of another program within 2 s of a refused trigger was called ours. The same holds when another scan ran already (EBUSY): its results are used as before, and it stays a scan of another program. A trigger without an answer from the kernel keeps the mark, because the scan can run.
- **A scan of another program within 2 s of our own scan is external (task 0539):** one trigger of ours now makes one scan start ours, not every start in the 2 s.
- **Two Wi-Fi scans that end in one second both count (task 0539):** the listener kept only the last ended scan of an interface, so a scan of another program in the same second as ours was not marked (`scan_external`).
- **Network manager events follow a renamed interface, and a source that refuses or does not answer cannot hold the reader (task 0539):** the name of a device was kept until the source started again, so a renamed or later added interface kept its old name (or none). A kept name is now used only while the kernel has the same interface with this name. A name that is only too old (10 minutes) is asked for again; while no such call works, it is used under the same condition. The bus call for a name is not made for a source at its rate bound, and after 5 failed calls in a row or 20 s of calls until the next 10-minute window or a restart of the source; such an event counts in the `gap` line. A device without a name is asked for again after 10 s, not at each signal.
- **The STUN request for the public address ends at its deadline also in a flood (task 0539):** datagrams that were not the answer and came without end could hold the request for longer than its 1 s. The loop now checks the deadline before each read.
- **The commands send the web token only to the linkwatch service (task 0575):** `web approve`, `web devices`, `web guests` and `web revoke` checked only a public text before they sent the token. While the service was stopped, another user of the computer could hold the port, answer this text and get the token. The commands now read from the kernel who holds the port (`/proc/net/tcp`, `/proc/net/tcp6`): each listener that can take the connection, and the program that accepted it, must belong to the owner of the data directory or to root (a connection of root counts only when root also listens on the port). This is checked before the connect and again on the open connection, just before the token goes out. In each other case the command sends nothing, ends with exit code 1 and says why and what to do. A program that answers very slowly holds a command for 1 second for each answer, not for hours. Limits: the commands refuse on a system that starts with `ipv6.disable=1` and outside Linux (LIMITS). If another person could use your computer while the service was stopped, make a new token: `sudo linkwatch web token --new`.
- **A flaky test of the route back to a peer (task 0851):** on a host with the address `.252` of a /24 network the test asked for the route to the broadcast address, which has none. The test now asks the kernel only about loopback. The answers of linkwatch do not change.
- **A flaky test of the manager event time (task 0581):** the stored time of a line at exactly .000 ms has no fraction (`...:06Z`); the test wanted `.000`. The test now checks the instant (whole milliseconds). The stored format does not change; every reader takes a time with or without the fraction. A store test covers .000 and .120 ms.
- **A failed scan trigger is no scan of ours (task 0580):** the start of our own scan is noted when the kernel takes the trigger, not before. A refused trigger leaves no mark: a later channel loss or survey reading is not called our own scan, and the next scan may start at once. A scan that is too close to the last one gets no mark, even for a moment.

- **Errors of `mark`, `level` and `calibrate` do not show the data directory (task 0578, review 0563):** they say where to find the path (`data_dir` in the config or `--data-dir`; `linkwatch check` shows it). The exit codes do not change. The line `written: <path>` of a successful `calibrate` still shows the path.
- **The shared-WAN rule of a speed test uses a stronger key than the gateway address (task 0544, review 0541 f1):** two routers with the same private default address (for example two at the vendor default) counted as one WAN, so a real outage of the other WAN in a speed test was own load. The strongest key that both paths have decides: the public address (STUN, class `public` only; a CGNAT or private address is no key), then the gateway MAC hash (link events of one run; a repeater can rewrite it), then the default gateway address. Limit: the gateway MAC hash is in a link event only after a change of the gateway neighbour, and STUN is off by default, so many sessions still use the gateway address.
- **The web UI says "WAN reconnected" for a WAN uptime reset (task 0544, review 0541 f2):** the cause label and the evidence line in English and Ukrainian, as the CLI and Markdown since task 0541.
- **`meta.json` `clock_synced` is the NTP reading, not a running daemon (task 0544, review 0541 f3):** a new session writes the same reading as the host samples (unknown when chrony cannot be asked). The session loader takes "synchronized" from `meta.json` only when the session has no host samples and a version newer than 1.1.1 wrote it: 1.1.1 and older wrote it for any running NTP daemon (review 0544 f2). The support pack then does not list "System clock verified NTP-synchronised" without a reading; it shows the existing NTP warning instead (for example the two v0.13.0 golden sessions).
- **Power save that was never read is not "off" (task 0544, review 0541 f4):** a support pack listed "Wi-Fi power-save disabled on monitor adapter" for a Wi-Fi path without any power-save reading. It is now listed only when every Wi-Fi path with link has readings and none said "on".
- **A long run of hex digits and colons no longer shows an address after its first one (task 0547, review 0545 f8):** in a run of more than 8 groups (`<8 groups>:fd12:3456::1`), the address after the first one stayed visible to a guest, a push and a strict support pack. Each address of the run is now masked.
- **One rule for MAC-form path names in JSON (task 0547, review 0545 f1):** the guest view, the evidence bundle and the admin support pack use one walk; a bundle line also shows the alias in a string that is not an `iface` field. Two keys that become one alias: the first in key order stays, also in a bundle line (it was the last there).
- **Some journal lines no longer hold an address, a place name or a pairing code (task 0546, review 0542 f1, f2):** these lines changed: the ISP hop and gateway addresses of the hop discovery and the first four characters of an approved pairing code are at DEBUG; "switching to a new session" has no point or label; the "task stopped" and panic lines show the session time stamp, and their error and panic text has IP and MAC addresses replaced by `[hidden]` (other private data in such a text cannot be found by its shape). Limits: a panic text keeps a MAC address that mixes `:` and `-` (no Linux tool prints this form); the store lines about a file name its path (with the point name).
- **Journald: every line has its level, and the stream check is exact (task 0546, review 0542 f3, f4):** a text of many lines (an `assert_eq!` panic) gave only its first line the level prefix. Each line has it now. The journald log is chosen only when `JOURNAL_STREAM` names the device and the inode of stdout; a process that only inherited the variable keeps the plain log.
- **A path that goes away and returns logs its failure again (task 0546, review 0542 f7; task 0552):** the Wi-Fi poll drops the repeat state of "station read failed" for a path that it no longer polls, so a returning interface starts with a first line and reports no old count. A poll period longer than 30 minutes (up to a day) no longer loses the "works again" line.
- **More journal lines hold no place name and no address (task 0552, review 0546 f1, f2):** the session start and stop lines, the retention deletion lines, the unreadable evidence index line, the two session reader warnings and the note "network differs from session" show the session time stamp (with its `-<n>` when two sessions start in one second), not the point. Limit: a point that ends in `-<digits>` shows those digits. The note in the events of a new session keeps the full name of the session before; only its journal line has the stamp. The web server logs its port at INFO ("web: UI on port <port>"); the listen address and the peer of too many wrong tokens are at DEBUG.
- **A guest flag in the status API; the UI hides the gateway from a guest (task 0550, review 0545 f3):** `/api/status` has a new field `guest` (true for every reader but the owner; the owner view only gains it, as false). The UI reads it and no longer tests the value `0.0.0.0`. The gateway in the Wi-Fi link card and in the router hop of the path strip showed `0.0.0.0` to a guest; it shows "hidden" now. The owner keeps the address. A status without the field (an old cached one) counts as not a guest; the server hides the values in any case.
- **The text masker keeps code paths, and the panic text uses this masker (task 0553, report 0552):** a guest, a push and a strict support pack read `cor[hidden]ll::BorrowError` for `core::cell::BorrowError`, because `e::ce` has the form of an IPv6 address. A part of a word in a path with `::` now stays, when no home network can have such an address. Limit: a path whose names are hex digits only (`a::b`) is still hidden. The "task stopped" and panic lines now use the same masker: they show `[hidden]`, not `<address>`, also for an address in a range or next to a hex word (`192.0.2.1-192.0.2.9`, `cafe:192.0.2.1`, `192.0.2.1-eth0`), which the limit of task 0546 above left visible.
- **Store lines and errors name the session by its time stamp (task 0555, review 0552 f1):** the lines at INFO and above about a session that opens, a day file (compressed, in use, removed, repaired, write failed), a temporary file, the evidence files, the report parts, `meta.json`, the evidence level file and `control.json` show the time stamp and the file name (`20261201T101010Z/events-20261201.jsonl.gz`), not the data directory and the point. The errors of a session open, of `summary.json` and of a missing session directory do the same. A directory with another name shows as `<dir>`. The full path is at DEBUG. Limit: an interface name made from a MAC (`wlx<12 hex digits>`) is still in the journal (task 0556).
- **The journal holds no MAC-form interface name (task 0556, report 0555):** an interface name made from a MAC (`wlx<12 hex digits>`, `enx…`, `wwx…`) shows as its alias (`wifi-usb`, `eth-usb`, `wwan-usb`) in the lines of the run, the probes and the start check, also inside an error text. This closes the limit of task 0555 above. Two adapters of one kind show the same alias. Stored data, events and reports keep the name. Limits: the note "network differs from session" at the start of a session after a network change, and the line of an alert that could not be delivered, still show the name.
- **Start errors and the start check do not show the data directory (task 0556, review 0555 r2 f2):** "cannot create data dir" and the lock errors show `<dir>` and say where to find the path (`data_dir` in the config or `--data-dir`; `linkwatch check` shows it). The start check lines and the warning about a guests file that is not valid show no data directory either.
- **`compare` and `support-report` name the session that does not exist (task 0556, review 0555 r2 f1):** the error was "session directory not found: <dir>"; it is now "session not found: <path>", as `analyze` says it, and the path ends with the argument.
- **The Wi-Fi link card shows no noise floor and no busy value of the old channel after a roam (task 0561, review 0557 f1-f5):** the card uses the last channel survey only when its frequency is the frequency of the link; until the next survey of the new channel the two rows are absent. A survey without a noise floor reads "not reported by the adapter", because the adapter can report one in another survey. A channel load that the access point announces above 0 and below 0.5 % reads "<1%", not "0%", and its label ("channel load it announces") differs from the label of our own measurement ("Channel busy").
- **The Now view and the guest view show no channel value of the old channel after a roam (task 0562, review 0561 r1 f3):** the details of a path card show "Channel busy" only when the last survey is of the frequency of the link; with no association or an unknown link frequency the row is absent. A guest sees the load that an access point announces only for an associated access point on the link frequency.
- **The evidence bundle keeps the load that an access point announces (task 0561, review 0557 f6):** a network of a scan line in a bundle has `bss_load_stations` and `bss_load_util_255` when the access point sent them. No other field is new.
- **The last known journal lines with a MAC, a data directory or a point name (task 0560, review 0556):** the note "network differs from session" and the line of an alert that could not be delivered show the alias of a MAC-form interface name (`wifi-usb`). This closes the limits of task 0556 above. The stored note and the alert key (also the cooldown key) keep the name. The line about a view-only approval that was not claimed shows no data directory. A start with a point that the site file does not have names the setting (`--point`, or `point` of `[site]`), not the point. The errors "session not found" and "no sessions" of `analyze`, `compare` and `support-report` name `data_dir`, not its path. Limits: two USB adapters of one kind have the same alias in the journal, because a part of the MAC would tell them apart only by showing it; the events of the session keep the full names. A saved point (`control.json`) that the site file no longer has is still named in one warning at the start.
- **The last point value and data directory texts (task 0563, report and review 0560):** the warning about a saved choice (`control.json`) that is ignored says why, without the point; the web API still answers with the point that the person sent. This closes the last limit of task 0560 above. The error for a session name that is not valid (for example from a point of 120 characters) shows its length and the limit, not the name; the web API answer to a switch that fails for this reason has the same text. `linkwatch evidence` names `data_dir`, not its path, when there is no session, and names the session of a missing bundle by its time stamp. Limit: `linkwatch mark` and `linkwatch level deep` still show the data directory when they cannot use it.
- **The CVE check no longer fills in a name that a person set on the router (task 0579):** the UPnP `friendlyName`, the SNMP `sysName` and the title of the admin page were used as the router model. The model fills the CVE form, and a click sent it to CIRCL or NIST NVD; such a name can hold a person or place name. The three are now labelled details of the router audit only. The SNMP `sysDescr` (it can hold the host name) no longer fills the firmware field. The live router card and `linkwatch check` also show no `friendlyName` as the model. A model from UPnP `modelName`, TR-064, OpenWrt or MikroTik still fills the form; for a router that gives only a name, type the model.
- **The statistics do not count yesterday as a day without data just after midnight UTC (task 0599):** the summary of a day comes 10 to 11 minutes after the day ends. Until 30 minutes after midnight, a day with recorded data and no summary is not in `days.not_measured` of `/api/stats`, and the change against the previous period (page, digest) is computed without it. The page does not say yet that this day waits for its summary.
- **The support pack masks a header credential that starts with a separator whole (task 0599):** of `Authorization: Basic :a&x` it showed the part after `&`. A credential with `ssid`, a backslash or `&quot;` in it reads as before.
- **Each request of the support pack says when its list of times is cut (task 0599):** only the request about the access line had the note "The list shows the newest 5 of 8 times", and not always. The note now also says what a time is: one for each outage of each path, so two paths in one outage give two times. The Ukrainian note now says the same as the English one, and the request about drops under load lists the newest times, not the oldest.
- **The method line of a pack with different tick times is true for each session (task 0599):** it says "every 1.0 s or slower" when one session measured every second and another one more slowly.
- **The Markdown report explains a suspended host as the web report does (task 0599):** the suspend explains only the reconnect after the resume, not a longer outage. The report also says "1 more anomaly", not "1 more anomalies".

### Internal

- **Each stored value has a row in one catalogue (task 0864):** `crates/lw-model/src/catalogue/` says for each value of a session its kind, unit, base, period, form of "not read" and first reader. A new field without a row fails a test that names it. No stored data changes.
- **The tests of the running web server hold their port from the start (task 0828):** a port that was free on `127.0.0.1` can be taken on `0.0.0.0`. Then the web server did not start, and a CI run was red by chance. The test of the commands now also waits until the web server answers, and its data folder is in memory: a slow disk does not make a command fail.
- **The tests make each `Sample` from one base value (task 0184):** `lw_model::test_util::base_sample`, behind the feature `test-util`, replaces 44 literals that named every field, in 41 files. A new field of a sample now needs one value for the tests. Product code and the test of the stored format still name every field, so a new field stops the build there. A release build has no `test-util`. No change of behaviour.
- **A new field stops the build until the guest view and the evidence bundle decide it (task 0751):** both rule sets name every field of a record and of an event. Before, the bundle copied each new number of a record and dropped a new event kind without a word. In the power save map of a host line (`wifi_power_save`), both keep only the keys that hold no address, MAC or network name.
- **A missing macOS runner no longer makes `master` red on GitHub (task 0764):** the check on a macOS runner is now the workflow `macos`, which runs each night and by hand, not for each push. The Windows check stays in `ci`. A release needs one green `macos` run on its commit: `packaging/publish-release.sh` stops without it and names the runs that it found.
- **GitHub checks each crate and each feature on macOS and Windows (task 0612):** the new CI job `native` runs `cargo check` with all features on both systems, so a Linux-only call in `lw-tls` or behind `cve` or `alerts` makes it red. It runs no test there.
- **Each failure scenario that is not `partial` needs a test (task 0152):** `tools/check-scenarios.py` skipped every row of `docs/FAILURE-SCENARIOS.md` without the word "tested", so a new `handled` row had no check. Now it skips only a row whose status, the first word of the last cell, is `partial` (today D6 and D8). An unknown or empty status fails too.
- **`scripts/verify-changed.sh` no longer gives a false green in three cases (task 0274):** a shallow clone whose `origin/master` has no common commit with the branch, and a renamed crate that includes UI files, now check the whole workspace; a source copy (`tar`) that fails stops the run with exit 2. A change in `src/web/ui/` now also checks `lw-core`, which includes the UI locale files, and the crates that depend on it. `rustfmt.toml` holds the edition, so the format hook reads no `Cargo.toml`.

- **The test code of `lw-run`, `lw-check` and `lw-web` compiles for Windows (task 0594):** `cargo check --workspace --all-targets` passes for macOS and Windows with no warning. A test that needs a symlink or an inode is Unix code; where only one check needs it, only that check is. Each test still runs on Linux. Limit: no test ran on Windows.

- **The test code of `lw-store`, `lw-session` and `lw-sense` compiles for Windows (task 0592):** a test that needs a symlink, a file mode or a POSIX error number is Unix code; the other tests compile for each system. The journal tests that need no fake sysfs are in `journal/portable_tests.rs`. Each test still runs on Linux.

- **`lw-check` and the binary have a seam for other systems (task 0590):** the ping group check is a Linux module (another OS reads nothing); `nix` is a Linux dependency of `lw-check`; the device and inode of stdout (`under_journald`) and the mode and owner calls of `level` are Unix code. On an OS that is not Linux `run` stops at the start with a clear message and records no session (tasks 0407 and 0408 lift this per OS). Where there is no Unix owner and rights, `level basic` and `level diagnose` refuse to change the config file, before the check for root. Linux behaviour is the same.

- **The run service has a seam for other systems (task 0589):** the 4 notices to systemd (ready, 2 watchdog feeds, stopping) go through `service_notice.rs`; `sd-notify` is a Linux dependency. Signals are Unix as before; another system stops on ctrl-c. File mode, `chown`, `fchown` (on the open file) and the inode of the level cache are behind `cfg(unix)`. The host name comes from `lw_sense::host::host_name`. Linux behaviour is the same; no golden file changes.

- **The one-shot reads of the sensing crate are Linux modules (task 0588):** the reads of sysfs, procfs, `/run`, the leases, the resolver files and the interface index have a second file for other systems, where nothing is read. A value that can be unknown is unknown there; the clock is unknown, not "not in sync". `lw-sense` and `lw-speed` now compile for macOS and Windows. No change of behaviour on Linux.
- **The probes have their system calls in one place per system (task 0587):** the bind to an interface, the socket error queue and the table of error numbers each have a second file for other systems. There the bind fails with `bind_failed`, so no probe leaves without the bind and none counts as loss. Windows has its own table with Winsock numbers. No change of behaviour on Linux.
- **The netlink sockets of the sensing crate are Linux modules (task 0586):** Wi-Fi, link events and kernel events have a second file for other systems, where the open gives an error and no value can exist. `netlink-sys` is a dependency on Linux only. No change of behaviour on Linux.
- **The session store no longer depends on the sensing crate (task 0583):** the host clocks and the boot id are in the new crate `lw-clock`, and the run gives the store the check "is the clock in sync". Each retention pass asks it, as before, so age deletion still starts after a late NTP sync. No change of behaviour on Linux.
- **The session store compiles for Windows (task 0584):** file and directory modes are set on Unix only (the same modes as before), the address salt comes from `getrandom`, and the free disk space is "not read" on a system without `statvfs`. No change of behaviour on Linux. Limit: on Windows the salt file and the evidence directories get the default rights.

## [1.1.1] - 2026-12-20

Patch release. It closes the leaks of the guest view and the text masker that the second-family review of 1.1.0 found, and it makes the measurement and the journal more honest. No config key changes: a downgrade to 1.1.0 needs no edit. Known limits are in the entries: the old evidence bundles keep a raw interface key (an admin pack aliases it), and the journal still shows some addresses and place names at INFO (task 0546).

### Fixed

- **Journal (task 0542):** one line for a path going down or up, a verdict change, a clock jump, a suspend and a host alert. Repeated "station read failed" / "survey failed" log once, then a count when the read works again (and every 3600 failures). Under journald each line has its priority (`journalctl -p warning` works) and no colour codes. The ISP hop address, the router gateway address (also inside the UPnP error text) and the point/label names moved to DEBUG. A panic logs its cause, place, thread and session. Limit: the hop address in `probe/mod.rs`, the pairing prefix and the place name in two session lines are still at INFO (task 0546).

- **Our speed test on one path is own load on the other paths behind the same router (task 0541, rule A15):** a sample marks only the tested interface (task 0354), so a drop of the other path during the test was a network incident that blamed the line. The analyzer now adds the time of each speed test (from the `speed` stream) to the episodes of every other path that had the same default gateway. Both paths down in the test: one load incident, no network incident. Only the other path down: own load, as for the tested path (A14). A path behind its own gateway (its own WAN) keeps a network incident. Limit: the idle RTT lists of the other path still take the test seconds.
- **A tick without link is "not measured", not 100 % internet loss (task 0541):** an unplugged cable or a Wi-Fi path without an address stored `net` as 0 of 3, the same as 3 lost probes, and the live view, the live minutes and the minute chart from disk counted an internet failure each second. New samples store 0 of 0. Old files keep their counts.
- **A gateway probe that was not measured is not gateway loss (task 0541):** a local socket error (removed from the sample) counted as a lost router ping in the loss window and could make the path `degraded`.
- **An NTP state that cannot be read is unknown, not "synchronized" (task 0541):** chrony that does not answer (`cmdport 0`) or only an ntpd pid file gave `clock_synced: true` in the host samples. It is now absent (unknown). Not changed: `meta.json` still says synchronized when an NTP daemon runs.
- **IPv6: a gateway that was not measured does not make `lan_down` (task 0541):** with the IPv6 internet lost and the IPv6 gateway probe left out by a local error, `state6` was `lan_down`; it is now `wan_down`.
- **A WAN uptime reset is a WAN reconnect, not a router reboot (task 0541):** the router uptime from UPnP is the uptime of the WAN connection. The evidence text now says that the router's internet connection reconnected, and this hint alone gives medium, not high, confidence. The cause key `router_reboot` stays. Not changed yet: the web UI label and its translation still say "Router rebooted".
- **Speed findings need real samples (task 0541):** a speed test that ended with an error no longer counts in the speed medians. The evening speed finding needs at least 4 evening tests on at least 3 days, and a Wi-Fi path never gives it (the radio is part of that measurement).
- **A guest, a push and a support pack no longer get some addresses, MACs, SSIDs and MAC-form path names (task 0540, review of 1.1.0):** a guest (view-only or anonymous) got the IPv4 address and the gateway of a path (`/api/status`, the events, the live feed), the target of a trace, the server address of a speed test, the start check lines with the host and gateway addresses, the marks without the guest view (`/api/marks`), and the street address, the MACs, the BSSIDs and the notes of the site file (`/api/site`). A guest now gets `0.0.0.0` for an IPv4 address or gateway that is there (so "has an address" stays), no trace target, the form rule on the speed URL and error, the start check lines and the marks, and the site plan without those four fields. The text masker now also masks an IPv6 address followed by `.` or `:` and a word or a port, finds the MAC-form zone of a kept IPv6 address, and finds an SSID in escaped quotes (JSON in JSON) or after `(`. An evidence bundle gives the power save map of a host line with the path alias as key, and the line and the note of a mark in a support pack go through the text rule of the pack. The owner view does not change. A test calls every JSON route as a guest over one fixture with each kind of private value; a new route fails it until it is listed. Limit: an evidence bundle written before this fix keeps a raw MAC-form key in its power save map, and an `admin` pack copies it.
- **Guest and masker follow-ups (task 0545, review 0540):** an SSID in JSON in JSON that holds a quote (`\"a\\\"b\"`) no longer shows the text after the inner quote: a run of 1 or 5 backslashes before the quote ends the name, a run of 3 is a literal quote, any other run keeps the name open. A long run of hex digits and colons (for example 4 KiB of `1:`) took 0.4 s per text in a debug build and grew as L^3; the address reader now reads at most 64 bytes of a run, and the whole text is linear. An `admin` support pack that copies an evidence bundle written before task 0486 now shows the path alias for a MAC-form name, also as a key of the power save map. A guest reads "hidden" for the path address and the gateway (path card and link event), not `0.0.0.0`; EN and UK. The guest route test follows each merged router and a route path on the next line, and checks the status code of each route. The owner view does not change. Limit: the Wi-Fi tab and the topology still show `0.0.0.0` as the gateway to a guest.

## [1.1.0] - 2026-12-16

Downgrade to 1.0.0: first remove `targets.stun` from `/etc/linkwatch/linkwatch.toml`, if you set it. 1.0.0 does not know the key and does not start with it. 1.1.0 also stores 5 new host alert kinds (`HostAlertKind`): `driver_reset_soft`, `ac_power_lost`, `ac_power_back`, `vpn_up` and `vpn_down`. 1.0.0 reads each of them as `Other`, and there every host alert counts for the canary: an outage near such an alert gets the mark "canary not healthy". 1.1.0 does not count these 5.

### Added

- **Wi-Fi station details are collected (task 0223, part a):** the station poll also reads the TX rate (`tx_mcs`, `tx_nss`, `tx_rate_width_mhz` from the rate's own flags; HT index 8-31 is stored as MCS `idx % 8` on `idx / 8 + 1` streams), `expected_tput_mbps`, `beacon_rx`, `rx_drop_misc`, `chain_signal_dbm` (at most 4 chains), `inactive_ms` and `fcs_errors`. All are optional and missing when the driver does not report them (`brcmfmac` reports few); a bad attribute loses its own field only. Collect only: no analyzer rule, cause or text uses them yet (part b). Old sessions load and give the same output.
- **Network manager codes from D-Bus (task 0426, collect only):** a new reader on the D-Bus system bus stores the NetworkManager device state changes (new state, old state, reason as numbers), the wpa_supplicant disconnect reason (IEEE 802.11 code), the iwd station state and the systemd-networkd operational state (fixed codes) of each path of the run, as the new event `manager` with the time in ms. It stores no D-Bus object path, connection name, SSID, MAC or address, and nothing about an interface that is not a path. A source that cannot be read gives one `not_seen` (`no_bus`, `not_running`, `permission`, `not_linux`) until it is read again; a start or stop of a manager gives `service_up` or `service_down`; more than 60 events of one source in 10 minutes, and an event whose device name could not be read (timeout, access denied), give one `gap` with the lost count; the stop request writes the count of the open window. It runs at every evidence level. The bus policy of wpa_supplicant and iwd allows only root and a group (`netdev` on Debian): with the standard unit they are `not_seen` `permission`. New dependency: `zbus` 6.6.0 (pure Rust). No analysis reads the event yet; the evidence bundle keeps only its kind.
- **A `path_trace` event names why a trace ended (task 0516, review 0483 r1 f5b):** the new optional field `error` holds the socket error code (for example `permission`), as `pmtu` does. A trace that ended on a socket error is no longer the same line as one that found no hops. Old sessions have no `error`.
- **Public address change and CGNAT, collected (task 0225, part a):** a new optional key `targets.stun` (a list of IPv4 `"address:port"`; empty by default = off, no task and no packet) sends a STUN Binding request (RFC 8489) through each good path every 5 min and once after the path recovers. A `public_addr` event (`iface`, `source: stun`, `hash`, `class`: `public`, `cgnat`, `private` or `unknown`) is written on the first answer of a run and then only when the address or its class changes. The address is never stored, logged or shown: `hash` is the first 16 hex digits of SHA-256 over a per-session random salt (the new file `<session>/addr_salt`, mode 0600, never in `meta.json`, the API, a support pack or an evidence bundle) and the address; the port is not hashed. A change counts only after the same server gives it twice, and a NAT pool that gives each server another address makes no event. CGNAT is read from the ISP hop of the path (`Ipv4Scope`); an unknown hop is `unknown`, never `public`. No answer is no data, never an outage. A guest view clears the hash. No verdict, finding or text uses the event yet (part b). Cost: about 24 packets per hour and 30–45 KB per day per path. New API types `PublicAddrEvent`, `PublicAddrClass`, `PublicAddrSource` (added only).
- **`linkwatch check` has an `alerts` line (task 0520, part a):** `info` when `[alerts]` is off; `ok` with the host of `webhook_url` (never the path or the token) when on; `WARN` with a fix when `digest` is `weekly` or `monthly` while `enabled = false`, and when `enabled = true` has no valid `webhook_url`. EN and UK.
- **`linkwatch check --alert-test` sends one test push (task 0520, part b):** it uses the URL, the token and `[alerts] lang`, prints `sent: <HTTP status>` or `failed: <reason>` (for example `failed: webhook returned HTTP 401`, or a timeout after 5 s), and exits with code 1 on a failure. It runs no check, and it never prints the URL path or the token. With `enabled = false`, or in a build without the cargo feature `alerts`, it says so, sends no push and exits with code 1. New flag only; `testdata/compat/cli.txt` gains two lines. The send is `lw_run::alert_test`; the binary does not import `lw-notify`.
- **Daily-use guide and a full example config (task 0519):** `docs/INSTALL.md` has a section "Daily use" with numbered steps: ntfy `[alerts]`, how to see that a push arrives, the "Bad now" mark (web button and `linkwatch mark`), the Statistics panel (Sessions tab) and `[alerts] digest`. It says that a view-only guest cannot mark (the button is hidden and the API answers `403`, by design) and that today shows in Statistics only after its UTC day ends. README and `docs/FEATURES.md` name the mark, the Statistics view and the digest. `examples/linkwatch.toml` now has a commented line with a reason for `alerts.digest`, `evidence.level`, `storage.retention.bundle_share_pct`, `bundle_max_age_days` and `daily_max_age_days`. A new test in `lw-config` reads `testdata/compat/config-keys.txt` and fails when a listed key has no `key =` or `# key =` line in the example.
- The Wi-Fi poll sees a Wi-Fi driver or firmware restart that keeps the interface: a new crash dump in `/sys/class/devcoredump` for the Wi-Fi device gives the `driver_reset` alert (detail `devcoredump`); weak signs (the carrier changed and the connection time went back with the same access point, or the received packet counter went back) give the new `driver_reset_soft` alert. The analyzer does not read `driver_reset_soft` yet. No new capability.
- **Every Wi-Fi scan marks the tick (task 0220, H6):** a listener on the nl80211 `scan` group sees the scans of NetworkManager and `wpa_supplicant` too, also with `scan_s = 0`. Such a scan sets `scan_active` while the Wi-Fi path has link (so the existing suspect `scan` covers it; on a lost link the supplicant rescans to reconnect, and those rescans do not hide the outage live) and the new optional `Sample.scan_external = true`; our own scan gives `false` (a start within 2 s of our trigger is ours). A scan without an end event is closed after 15 s. Without the listener (no nl80211, a read error) and on cable paths the field is missing: unknown, never false; old sessions load unchanged. Limit: firmware-offloaded background scans send no event and stay unseen. The evidence text "a scan by another program" and its advice come later.
- **Host power source, power profile and VPN state in the host samples (task 0219, part a: collect only):** a `HostSample` has the optional fields `on_battery` (a Mains supply is off, or a battery discharges; missing source: unknown, never "on mains"), `power_profile` (`/sys/firmware/acpi/platform_profile`), `tunnel_up` (a tunnel interface is up) and `vpn_default_route` (the kernel sends the internet through it). The rules are the ones of the run counters (`sentinels::supplies`, `sentinels::vpn_state`), with no second rule; a monitored `wg0` path is not a VPN. The host alerts `ac_power_lost`, `ac_power_back`, `vpn_up` and `vpn_down` come on a change between two known values only, and they do not change the canary health or `network_caused` (`HostAlertKind::affects_canary`). Old sessions load unchanged. The analysis (suspect `PowerChange`, blind M7, Observer Trust reasons) is part b.
- **One text masker (task 0492):** the support pack, the push and the web view of a reader that is not the owner mask addresses, MACs and SSIDs with one masker (`lw_model::mask_text`); before, each had its own and they differed. A guest now also loses a MAC after `:` or a hex letter, an SSID in the forms `ssid=Home`, `"ssid":"Home"` and `SSID: Home`, and an SSID whose quote never ends; a pack (strict) and a push count escaped quotes in an SSID and mask an address glued to a word (`10.0.0.1.example`, `xcafe::1`). One IPv6 scope rule (`Ipv6Scope`): a push hides a 6to4 address of a private IPv4 address, and a speed-test redirect to 2001:db8::/32 is refused.

### Changed

- **Web UI shows the networks of the last 4 scans, not one scan (task 0515):** `GET /api/scan` lists each network of the last 4 scans (1 hour with the standard profile, 900 s per scan; a network not seen for 1 hour is dropped) with its newest values. `ScanEntry.sightings` gives, for each network of `report.bss`, the age of its last sighting and `in_last`. The networks table, the spectrum and the site map mark a network that the last scan lacks (dimmed, with its age), and the summary counts only the networks that are there now. The scan frequency does not change; the list is empty again after a restart. The guest view hides the names and BSSIDs as before. EN and UK.

### Fixed

- **The support pack prints a degraded signal as degraded (task 0373 f4, task 0516):** a point at a median of -67.4 dBm has the status "Degraded", but its row printed "-67 dBm", which reads as not degraded against the limit "below -67". It now prints "-67.4". One rounding rule (`printed_dbm_for`) serves both limits; the print against the weak limit (-75 dBm) does not change.
- **Router resets replace "the network stayed healthy" in the headline (task 0263 item 1, task 0516):** with router resets that no incident names, the headline said "healthy (N observer-host incidents excluded)" or "(N drops during our own speed test excluded)" and hid the resets. It now gives the `router_resets` sentence, as it did for a clean session. A network incident still names its layer; an observer-host incident is still never blamed on the network.
- **The access-line ask says when its list of times is cut (task 0169 item 1, task 0516):** the ask quotes at most 5 times, but its rationale said "only the 8 outage(s)". It now adds "The list shows the newest 5 of 8 times." (EN and UK).
- **The site plan (`/api/plan`) gives the availability of the report (task 0261, task 0516):** it read `summary.json` only, which covers the last run and counts observer time, so it could differ from the session list. It now reads the same report number as the session list, and `summary.json` only when no current report exists.
- **The bundle copy of a `pmtu` or `path_trace` event keeps the socket error code (task 0516, review 0483 r1 f1):** a redacted bundle said "no sizes" and not why. The code is a short fixed word, never an address or free text.
- **A day file left by a clock step that stays is compressed later (task 0516, review 0497 r1 f2):** after a step of 2 days or more the left file stayed plain for the whole run. It is compressed when the step has lasted an hour. A short step still leaves it alone.
- **A stall of the run loop gives one heartbeat, not two (task 0516, review 0497 r1 f3).**
- **The Statistics panel loads when the page opens (task 0531):** the panel was empty until a person picked a session or changed the period, because the start of the page never asked for `/api/stats` (a `#sessions/<id>` link sent no event either). It now loads once at the start, for the owner and for a guest, and again every 5 minutes, like the session list. It shows a loading line (EN and UK) until the first answer of a period; the error state with retry stays. The numbers are of all sessions, so a change of session no longer reloads them. When the period changes while a load is in flight, the last choice wins. A failed 5-minute refresh keeps the numbers on screen (like the session list); the error state shows only when no numbers of the selected period are on screen (first load, or after a period change), and a language change never draws old numbers over it or over the loading line (review r1 f1, f3). Web UI only: no API change.
- **Host alert pushes are words in the alert language, and a restart does not repeat them (task 0521):** the push of the host alerts `wifi_power_save` and `clock_unsynced`, and of their "cleared" pushes, had the raw code as title (`linkwatch: clock_unsynced`), an English technical body, and ignored `[alerts] lang`. The title is now a sentence in `[alerts] lang` (English when unset, natural Ukrainian for `uk`), with the code in brackets, for example `Clock lost NTP sync [clock_unsynced]`; the body is a sentence too and names the interface. The words come from message codes (`host_push.*`); the Ukrainian text is the one of the web UI (`locale_uk.ts`, key `m.host_push.*`), as in the support pack. Before, a host alert that was active before a restart of the service (an upgrade, a crash, a reboot) pushed again at each restart, because the cooldown lived in memory. Now the run reads the events of its own session at the start: a start or a clear that the session already has is not pushed again, a new condition still pushes, and so does the clear of a condition that was told but not cleared yet. A new session pushes as before. Limit: a condition that clears while the service is down gives no "cleared" push (the new monitor never saw it on); one that returns later in the same session is silent, as inside one run. The network outage alert is not changed.
- **Statistics: today is "in progress", not "not measured" (task 0522):** the summary of a UTC day exists only after the day ends, so on day 1 `GET /api/stats` said `days: {total: 1, measured: 0, not_measured: 1}` while the service measured. `StatsDays` has a new field `today` (0 or 1; no field removed or renamed). When a period holds today (UTC) and a session has lines of today but no summary exists, today counts in `total` and `today`, not in `measured` or `not_measured`. A day that ended with no data, and today with no line, stay `not_measured`. The panel says when today shows and adds a line while today is in progress (EN and UK). No live summary of today is made (owner decision, option a). Without `end`, `GET /api/stats` ends on today while today is in progress and the period that ends today still holds the last day with a summary; else on that day (`Summaries::default_end`). So Week shows 6 days and today, Day shows the last full day (not an empty today), and Month on the 1st shows the last month. An explicit `end` is not changed. The change against the previous period leaves the day in progress out and compares periods of the same length, so it does not look better by the missing day.
- **The guest web view names a USB adapter by its alias (task 0518, review 0492 r1 f3):** an interface name made from a MAC (`wlx00c0ca123456`) in free text, also after the zone of an address (`[hidden]%wlx...`), now reads `wifi-usb` (`eth-usb`, `wwan-usb`) as in the support pack and the push. Before, a guest saw the MAC. The owner view does not change.
- **The guest web view names a USB adapter by its alias also as a key (task 0527, review 0518 r1 f1, f2):** a path named by its MAC (`wlx00c0ca123456`) was still a raw key, with its MAC, in `/api/status`, `/api/minutes`, `/api/scan`, `/api/events`, the session events and the live feed (`name` and `iface` fields too). A guest now reads `wifi-usb` (`eth-usb`, `wwan-usb`) there. In `summary.json` a guest lost the entry of such a path in the maps `state_seconds`, `transitions` and `no_link_s`; the entry now stays under the alias. A key with an address, a MAC or an SSID still goes. Two adapters of one kind share one alias (as in the support pack): their entries in one map become one, the first by name. The owner view does not change.
- **The guest web view reads the alias in `/api/stats` and `/api/speed` (task 0528, review 0527 r1 f1, f2):** a guest got the raw name of a path named by its MAC (`wlx00c0ca123456`) in the paths, the changes and the outages of `/api/stats` and in the results of `/api/speed`. A guest now reads `wifi-usb` (`eth-usb`, `wwan-usb`) there, with the one masker `lw_model::alias_mac_names`. `/api/minutes?iface=` takes the alias from a guest, for the live state and for `?session=`; a raw MAC-form name from a guest matches nothing, so a guest cannot test a guessed MAC. A plain name (`wlo1`) works as before. The owner view does not change: the owner names a path as stored.
- The .deb postinst makes `/var/lib/linkwatch` (`linkwatch:linkwatch`, 0750) when it is missing, so the `check` that it advises before the first start no longer fails on `data_dir`. An existing directory stays unchanged.

## [1.0.0] - 2026-12-11

First stable release. The code is the same as 1.0.0-rc.1, except the version.

## [1.0.0-rc.1] - 2026-12-11

### Added
- **IPv6 is recorded, part b (task 0462, ADR 0012, collect only):** each tick probes IPv6 per path beside IPv4, with the hard limit probe timeout + 50 ms, also on a hot-added or IPv6-only path; samples get `gw6`, `net6`, `tcp6`, `dns6`, `state6` and links get `ipv6`, `ipv6_dad_failed`, `gateway6`; new `[targets] internet6` and `tcp6` refuse a NAT64, mapped or non-global address; `dns6` asks the IPv6 servers of the path's own link, then the global ones, else public ones, and `dns6_class` (`host` or `public`) says which kind answered; with `ipv6 = "off"` no IPv6 address of the link is read or stored; an error after the request left the host is `prohibited` (EACCES, EPERM) or `tcp_failed`, while every immediate TCP `connect(2)` error is local and not loss (review 0228 r2 f1, 0462 r1 f4); a session stored before 0462 does not continue under IPv6 probing. No verdict reads IPv6.
- **Escalation advisor (task 0432):** one pure rule (`crates/lw-core/src/advisor/escalate.rs`): at least 3 incidents in 7 days that end `inconclusive` with the same blind that a step removes give one step, a free physical step first (`no_wired_path`, `wifi_power_save`), then `escalate_diagnose`, then `escalate_deep`, then a second point or the pack. An accepted code is skipped. No new verdict or cause. `check` (a readiness caveat), the web (System tab, `GET /api/level` `escalation`) and the run (one log line a day, each code once) call it through one input, `lw_run::escalate_input`, on the daily summaries of 7 days; an outage of a daily summary keeps the blinds of its incident (`blinds`, optional). `[advisor] accept` takes `escalate_diagnose` and `escalate_deep`.
- **Scenario playbooks (task 0433):** `docs/PLAYBOOKS.md` with 10 playbooks (symptom, scenario rows, steps level by level, the physical step, when and to whom to send the pack) and the entry "I have this problem" in the Diagnostics tab (EN, UK): the steps of one playbook with the level in force, the cable path, the start check and the next step. One typed table (`src/web/ui/src/playbooks.ts`) is the source; the UI check fails when the doc differs or names a row or an advisor code that does not exist.
- **Evidence report part and `report` trigger (task 0427 part a2):** after the daily summary of a day is written, each `not_made` bundle entry of that day gets the report verdict, attribution and confidence of its incident (`made`) or `no_incident`; an incident that no bundle overlaps and that is not still open gets a `report` bundle; an entry that comes after the job of its day (an outage across midnight) is filled by one more job of that day while its day files exist. At most 50 mark bundles per UTC day; the next mark is recorded without a bundle (`mark_limit`) and a log line says so.
- **Mark lookup (task 0428, part):** one pure function says what linkwatch saw at a mark time: not measured, canary not healthy, inside an incident, a short fault near, or "linkwatch saw no fault at this time" (EN and UK); the mark request and its note check. The intake, `POST /api/mark`, `linkwatch mark` and the "Bad now" button are not in this change.
- **Bad-now mark (task 0428):** a "Bad now" box in the Now view (owner only; optional note and "started N min ago", EN and UK), `POST /api/mark` (token; a guest gets 403; one mark per 10 s, 429 with the id of the first), `GET /api/marks?session=`, `ReportResponse.marks` and `linkwatch mark [--note TEXT] [--ago SECONDS]` (a request file that the service takes within 5 s). Each mark is a `mark` event of the events stream (ADR 0018 option a) and asks for a `mark` evidence bundle 60 s after the mark time (day limit `MARK`). The report, the event list and the support pack list each mark with what linkwatch saw; the note reaches only the owner and the `admin` pack, never `isp`, `landlord`, a guest or a bundle. The Markdown report (`linkwatch analyze`, the web export with `lang=en|uk`) has a "Marks" table with no note; `linkwatch support-report` carries the marks too.
- **Statistics view and digest (task 0429):** `GET /api/stats?period=day|week|month|all[&end=YYYY-MM-DD]` and a Statistics panel in the Sessions tab (EN, UK) sum the daily summaries, so the numbers outlive the day files: availability per path, outages with where, start, duration and the canary mark, blame seconds, worst hours, and the change against the previous period ("not enough data" below half measured time). An outage with a canary that is not healthy or of unknown health is never network downtime. New key `[alerts] digest = "off" | "weekly" | "monthly"` (default `off`) sends a short ntfy digest (at most 1 KiB, numbers only).
- **Evidence readers, CLI (task 0427 part b):** `linkwatch evidence [<session>] [<key>] [--format text|json]` lists the evidence bundles of a session (the newest when none is named) or shows one bundle; it writes the `read/<key>` mark of a bundle it shows, never makes the evidence dirs, skips a newer bundle format with a note, and exits 1 for an unknown or bad key.
- **Evidence readers, web API (task 0427 part b):** `GET /api/sessions/{id}/evidence` and `/evidence/{key}` (types `EvidenceListBody`, `EvidenceViewBody`); only the owner role writes the read mark, a guest or open view does not; a key with `/` or `..` gives 404.
- **Evidence panel in the web UI (task 0427 part b):** the Sessions tab lists the bundles of the selected session and shows one (window, report part, layer per path, log facts, what was not seen), EN and UK.
- **Evidence in the support pack (task 0427 part b):** `admin` gets the bundles as written; `isp` and `landlord` get a short time line (start, end, layer per path) and, from log facts, only the template id and the time; `support-report --evidence` (web `evidence=1`) adds samples and events with the same allow-list. A pack carries only the bundles of the incidents it lists, the ticket text keeps room for them, an `admin` pack marks them as read after it is built, and a failed mark or an unreadable bundle never fails the pack or a read.
- **Not-measured time and a coverage line per path (task 0470):** time without link or address,
  without a probe result (`unknown`), with an observer fault, or without the monitor is "not
  measured": it is neither up nor down, and availability counts measured time only. Each path of
  the report has `IfaceReport.coverage` (measured, no link, no result, observer, no data; whole
  seconds that add up to the span). A path with 60 s or more not measured gets the finding
  `f_coverage` (it replaces `f_no_link`) and "measured N% of the time" beside its availability in
  the web report tile (the hint names every part), the session list (`SessionEntry.measured_pct`),
  and the support pack point row (EN and UK). The Markdown report has a `## Coverage` table. A
  cable measured for less than half the time no longer counts as a healthy cable in the pack.
  The session list takes this share from the same source as its availability (the report, else
  `summary.json`). `summary.json` adds `measured_pct`, `not_measured_s`, `coverage` (over the run
  span, so a host suspend inside a run is not measured) and `no_link_s`; the daily summary path adds
  `no_link_s`, `no_result_s` and `observer_s`. No new verdict; the headline does not change.
- **`linkwatch check --lang en|uk` (task 0479):** every check item (also the tethering line of
  task 0473), the `--deep` lines and the readiness block print in English or natural Ukrainian. The
  flag has the type and default of `support-report --lang`; without it the output is the English
  of before. The words are one table per item code (EN and UK side by side); the start check and
  the web get the same codes and English data as before.
- **Path trace and Path MTU collection (task 0226, docs/design/path-trace.md):** at evidence level
  `deep` only, a low-rate per-hop ICMP trace runs on an outage beyond the router (3 ticks; at most
  1 per 300 s and 96 per UTC day per path, 36 packets and 5 s per trace), plus a baseline trace
  per hour, and a raw Path MTU probe (sizes 1500 to 1280, DF, at most 18 packets) after `deep`
  starts and after a link change. New session events `path_trace` and `pmtu`; hop addresses are
  kept only for the ISP hop and public hops, and the bundle keeps public hops only as `pubN`. No
  analysis, no API type and no surface change.
- **Live canary mark in the web UI (task 0461 UI):** the Now view has one line of the live canary
  mark (`StatusResponse.canary`), EN and UK; no mark (an older server, or the start check has not
  ended) and stale data show no line. An outage alert row in the event list adds its mark (for a
  not healthy mark only the reason; the title already says it); the row tone stays the alert kind. The UK report line of a polluted session no
  longer repeats "в цьому сеансі".
- **Web report paths (task 0261 UI):** the availability tile and its "weakest path" note use only
  paths with a measured tick, as the session list and the support pack do (a configured cable with
  no link no longer shows 0.00 %). The incident row of a layer that one path named alone says that
  the router itself is not excluded; new API field `ReportEpisode.one_path_layer`.
- **Event list words for `rtnl` and `dhcp_lease` (task 0437 item 3):** kernel network messages
  and DHCP lease events have a short EN and UK line (the change, the lease parts that changed, or
  why the lease is not seen) instead of the bare kind code; no MAC hash and no lease address.
- **Canary health mark, live part (task 0461):** the run records each finished start check as `EventKind::Readiness` (next to `Start` when the check already ended); the outage alert has the canary mark of the outage (readiness, a host alert near it, a host stall): not healthy blames no network, in EN and UK; `AlertEntry.canary` and `StatusResponse.canary` (new type `DailyCanary`); the daily summary carries `readiness`, so a day built after retention deleted the start of the run keeps its mark. `linkwatch run` passes the level of the start check to the run; the session loader fills `Report.readiness` (the worst level of the runs in the report; a run without a level is unknown).
- **Evidence levels (task 0431):** `[evidence] level = "basic" | "diagnose"` and the command
  `linkwatch level` (`diagnose` writes the key and a unit drop-in for the journal group; `deep
  --hours N`, 1 to 72, sets more Wi-Fi, survey and host samples for a limited time without a new
  session). A new event `evidence_level` records the level and each change; `check` shows a level
  that is set but not met (never FAIL); `GET/POST /api/level` and the System tab (EN, UK) show the
  commands, and the owner sets and ends `deep`.
- **Evidence bundle, writer and loader (task 0427a, ADR 0018):** after a live outage of at least 5 s ends (+ 60 s), the store writes `<session>/evidence/<key>.json.gz` (samples, events, Wi-Fi, scan, log facts, counters and host lines around it, redacted at write time: no SSID, BSSID, address, note or point name) and `evidence/index.json`, with the 5 MiB day limit (network-caused bundles kept first), the head part of a long outage and crash recovery. `session::evidence` loads it; the web, CLI and pack readers come in part b.
- **Canary health mark, part A (task 0435):** one pure rule `verdict::canary_health` says whether
  the measuring host could be trusted: readiness at the start was not `NO-GO`, no host stall, no
  host alert from 30 s before to 15 s after (the analyzer's near window), and for a report Observer
  Trust is not `polluted`. The answer is `healthy`, `not_healthy` with a reason, or `unknown`
  (no readiness event: old sessions). New: `EventKind::Readiness` (the run writes it in task
  0461), `ReportResponse.canary` and a line in the web report (EN, UK), `DailyOutage.canary` in
  the daily summary (`DAILY_SCHEMA_VERSION` 2: the catch-up builds the days again; v1 files still
  read, with no mark), and `alert_text::outage_with_canary` (the live alert is wired in 0461). No
  new verdict, cause or attribution; the golden files do not change.
- **Readiness rule `wifi_not_connected` (task 0458):** the readiness advisor and the first-run
  card "Do this first" now show the OS step (`nmcli`, netplan, placeholders only) when a Wi-Fi
  interface is joined to no network. It is a caveat, not a blocker; a blocker stays on top and
  `[advisor] accept = ["wifi_not_connected"]` silences it.
- **IPv6 probes, part A (task 0228, ADR 0012 addendum, owner decision D2: collect only):**
  ICMPv6 echo, TCP connect over IPv6 and a DNS AAAA query over IPv6, each with an explicit
  timeout, and a round limit so IPv6 never holds the tick. New `[targets] ipv6 = "auto" | "off"`;
  with `off`, or with no global IPv6 address, no IPv6 packet is sent. A local send error is not
  counted as loss. No verdict reads IPv6, and nothing is recorded yet: the sample fields and the
  tick wiring are task 0462. `calibrate` and the DNS resolver set now warn when they leave out an
  IPv6 gateway or DNS server, without the address.
- **Wi-Fi not connected, adapters added later (task 0434):** `check` gives `WARN wifi <name>
  path not connected` (code `wifi_not_connected`) with the OS step (`nmcli device wifi connect
  "<network>" --ask`, a netplan `wifis:` block); linkwatch still never joins a network or handles a
  Wi-Fi password. In auto mode (no `[[interfaces]]`) the run adds a physical interface that
  appears later within 10 s, with no restart, and writes a `link_change` for it; with no interface
  at start it waits (a session note) instead of an exit and a restart loop, and `check` says "no
  network interface to monitor yet". The web start check card labels a path with no link that
  never answered "not connected".
- **Hot-added paths get all run tasks (task 0457):** a path that auto mode adds during the run is
  now also in the target watch (its targets reach `meta.json`; another network splits the session
  with `network_change`), the Wi-Fi station, survey and scan poll (power save and station data
  within one poll period), the Wi-Fi event listener, the rtnetlink and uevent listeners and the
  link counters. The add itself opens no new session.
- **Journal facts at evidence level `diagnose` (task 0423):** with the group `systemd-journal`
  (a unit drop-in, docs/INSTALL.md) the service tails the system journal from its start: kernel
  lines and the lines of NetworkManager, wpa_supplicant, iwd, systemd-networkd, dhcpcd and
  dhclient. A fixed template list gives `log_fact` events (Wi-Fi firmware restart, USB disconnect
  and reset, transmit timeout, OOM kill, supplicant disconnect with reason, DHCP failure) with a
  template id and typed fields only; the line text is never stored. A firmware restart or USB reset
  of a monitored interface also gives the existing `driver_reset` host alert (no cause). Without
  access: one `log_fact` `not_seen` entry per start. New dependency: `sdjournal` (pure Rust, MIT).
- **Daily summaries (task 0326, round 2c, ADR 0013 D6):** after each UTC day (plus 10 min) the
  service writes `<session>/daily/YYYYMMDD.json`: per path the measured and bad seconds, the
  outages of the day with their verdict and attribution, blame, the worst hours and the trust
  facts. Days without a summary are caught up one per 5 min, from 10 min after the start, newest
  first. The build runs on the one heavy queue. No report reads them yet (golden files do not
  change).
- **Continuous mode: the analysis window and the start of the kept data (task 0326, round 2b,
  ADR 0013 D4 and D5):** with `[storage.retention]` on, the live web report reads only the last
  7 days (3 days when the host has less than 384 MiB of RAM, or `max_age_days` when it is
  smaller). A new window is built on one background thread (the heavy queue), never on the tick
  task; while it builds, the web shows the last report with a line that says it is old. A report
  whose older data was deleted or is outside the window names where its data starts: a
  `monitor_gaps` line, the finding `f_data_kept_from` (time and rule: `age`, `budget`,
  `free_space` or `window`), the new optional report field `kept_from`, and the first line of the
  incident list (Markdown, web UI EN/UK, support pack EN/UK). An outage that runs at that time is
  cut there: it shows as "before <time>", with a lower-bound duration and at most medium
  confidence. The last retention event gives the findings `f_retention_age_waits*` (why age
  deletion waits) and `f_retention_over_budget`. In `stable`, the age deletion runs as a job of the
  heavy queue. Retention off: no change.
- **The service checks its host at start (task 0419, round 1):** `linkwatch run` runs the `check`
  items beside the measurement, which does not wait for it or stop for it. This run has no web port
  line, no line about the next start, and it triggers no Wi-Fi scan (`linkwatch check` still does).
  The journal gets `start check: GO|GO WITH CAVEATS|NO-GO; top action: …` and every `FAIL` line,
  also with `--no-web`. A run ends after 60 s at the latest. `GET /api/status` has the new field
  `first_run` (null after 60 minutes unless the level is NO-GO), and `POST /api/start-check` checks
  again (owner only, one run at a time, one start per 30 s; a run that hangs takes no new
  request). The card in the web UI comes in
  round 2.
- **Start check card in the web UI (task 0419, round 2):** the **Now** view shows the card below
  "What to do", in English and Ukrainian: the level, the top action, every `WARN` and `FAIL` line
  with its fix, and **Check again** (owner only; after a 429 it counts down). From 15 minutes after
  the start it shows one line per path from the session report; a path without data says so.
  **Hide** lasts until the next service start. The card adds no rule and does not change the title
  or the next step.
- **Sign in another browser by code (task 0443 step 2):** the sign-in page shows a code
  (`k7mq-2xfp`) and a QR code of `/pair?code=…`. The owner approves it from a signed-in phone
  ("Allow") or on the device with `sudo linkwatch web approve <code>`; without a code the command
  lists the waiting browsers. The waiting page signs in by itself within 2 s. A code lives 5 minutes,
  works once, and only the browser that shows it can claim the approval (its `linkwatch_pair`
  cookie). Codes are in memory only: a restart ends them. A token change between the approval and
  the claim ends the approval. Limits: 8 waiting browsers, 2 per address. The approval gives the
  owner token as the usual 90-day cookie, never in JSON. The token field stays as a fallback. New
  routes: `/pair`, `/signin.js`, `/signin/pair/status`, `/signin/pair/done`, `GET /api/pair`,
  `POST /api/pair/approve` (owner only). ADR 0016.
- **Guest view-only access (task 0443 step 3):** the owner approves a code as "View only" (the
  default on the Allow page) or with `sudo linkwatch web approve <code> --view [--name <name>]`.
  The guest browser gets its own 90-day cookie and the "View only" pill; it can read what the UI
  shows, but every method other than `GET`/`HEAD` and the routes `/api/pair*` and
  `/api/credentials*` give 403 before the handler runs. `sudo linkwatch web guests` lists the
  guests; `sudo linkwatch web revoke <name>|--all` ends them (an open live stream ends within 1 s).
  The service writes `web-guests.toml` in the data directory (mode 0600, only SHA-256 hashes, at
  most 20 guests). A new owner token ends every guest, also when the service was stopped. A guests
  file that is not valid gives no guest access, the owner keeps access, and `linkwatch check`
  shows a `WARN` line. New API: `ControlResponse.access` (`owner`, `view`, `open`), the `off` code
  `view_only`, `GET /api/credentials`, `POST /api/credentials/revoke` (owner only). ADR 0017.

### Changed
- Tests: `cargo test --release` passes as a normal user; tests that need the token-file owner test switch run only with debug assertions, and a release-only test shows the switch is off (task 0512).
- Packaging: the `.deb` file name uses the release tag version (`linkwatch_1.0.0-rc.1_amd64.deb`), because GitHub renames `~` in a release file name; the package version inside stays `1.0.0~rc.1`, so dpkg puts it before `1.0.0`. A release stops when a file name would change on upload or `SHA256SUMS.txt` does not list exactly the uploaded files (task 0511).
- Web UI: the Now badge counts the network-caused episodes of the whole session, also those not in the report list of the newest 100, and counts an open run once also when its episode is not in the list; an empty Now list and a brush range on older episodes say that older episodes are not in the list (task 0510).
- Fixed: the service no longer keeps one analysis of memory per thread after repeated web reports and support packs: all whole-session web builds run on one build thread (task 0508, ADR 0020).
- Web report: the incident count says "100 of 124" when the list shows only the newest 100 episodes; `GET /api/report` has the new field `episodes_total` (task 0507).
- `analyze --json`: a path without episodes now has `"down_s": 0.0`, not `-0.0` (task 0509).
- Fixed: after a host fault, a line that switches between ok and degraded leaves the mid-run `unknown` after 3 good ticks; past the 60 s driver-reset bound the live network run starts where the report episode starts (task 0505).
- Fixed: a restart with a clock behind the last line records a gap of 0 s, not a negative gap; a path with no gateway that moves to another subnet no longer gets a false high "DHCP server changed" alert, and a Wi-Fi path whose SSID is never read gets the rogue gateway check on its subnet; an IPv6 web client counts by its /64 for the per-client connection share (task 0506).
- Cleanup (task 0504): the retention line says "newly synced" (finding, `check`, web) and a deleted evidence bundle no longer names the rule of the deleted days; the web event list counts `bundle_*` rows of dev builds as bundles; the Now view canary line has its slot and the warn colour, and the not healthy lines (Now, report) name the reason once; the suspend evidence line says it explains only the reconnect after resume; docs: suspend, driver reset and overlap bounds (INCIDENT-ATTRIBUTION), the clock step of D7 (FAILURE-SCENARIOS), LIMITS rows for a captive portal, a computer that moves between networks, the web connection limits and the wrong-token limit, and the wait rules of the web token (INSTALL, web-token design).
- Fixed: an IPv4 probe that fails on the measuring host (no ping permission, out of file descriptors, socket or bind error) is no longer counted as packet loss; IPv4 and IPv6 share one local-error rule. A tick with no internet probe left is recorded as `unknown`, not an outage. A short run of such ticks keeps the path state (no flicker on a host without ping permission); a run longer than 2 TCP periods (at least 10 ticks) moves the state to `unknown` and ends a live outage (tasks 0500, 0503).
- Fixed: a driver reset at the start of an outage explains at most 60 s (re-probe, re-association, DHCP); a longer outage after a reset, also after a resume, counts for the network, in the report and in the Now view (task 0502).
- Changed: in the web UI one address can hold at most 32 of the 64 connections, a request body must arrive within 10 s after its header (else 400 and the connection closes), and the listener closes at the stop signal (task 0501).
- Fixed: a path that joins another network (another subnet or SSID) no longer makes a high "rogue_gateway" security alert and urgent push before the session splits; a new gateway or DHCP server on the same subnet still alerts high; the support pack flags a rogue DHCP server only when the DHCP server changed (a default gateway change no longer says "do not file an ISP ticket"); one gateway IP with two MACs on two paths is now medium, as a Wi-Fi repeater can cause it (task 0498).
- Fixed: the systemd watchdog is fed every 5 s, apart from `heartbeat_s`; `heartbeat_s` 40 or 60 no longer makes a restart loop (task 0497).
- Fixed: a clock step of more than one day (forward or back) closes the day file of the step without compressing it, writes one note, and goes on in today's file; the next start compresses that file and does not continue it. The writer never appends to a day file while its gzip runs: it waits up to 10 s for the gzip and then writes a new plain file next to the .gz; if the gzip takes longer, the records of that file are counted in a DroppedRecords event until the gzip ends (task 0497).
- Changed: meta.json stores the config with `web.token`, `alerts.bearer_token`, `alerts.webhook_url` and `router.nvd_api_key` as `<hidden>`. Sessions recorded before this version keep the values in clear text in their meta.json (task 0497).
- Fixed: a host suspend explains at most 30 s of an outage after resume; Wi-Fi power save explains a drop only when it was on at that drop; another path counts as failing too only when it failed for half of the outage; the headline layer counts network incidents, as the incident counts do (task 0496, arch review A f1-f4).
- Fixed: the web UI listener holds at most 64 connections and closes a connection that sends no full request header within 10 s (also an idle kept-alive one), so a LAN peer can no longer take the file descriptors of the measuring process; the service unit sets `LimitNOFILE=4096`; a probe that gets EMFILE/ENFILE records `fd_limit` (IPv6: not loss).
- Web UI: a stale sign-in cookie no longer counts toward the wrong-token limit on the sign-in page, its style and script, and the sign-in form. A browser with an old cookie always gets the sign-in form, and each typo counts once (task 0494).
- Security: the web UI answers `429` after 10 wrong tokens from one address in a minute (IPv6: per full address). Devices behind one address share the count. The speed test follows no redirect to a loopback, private, link-local or CGNAT address other than the address of the configured URL. A global address of a LAN device or the router's public address is not detected. `linkwatch config` hides secret values (`--show-secrets` prints them). Guests keep 4 live slots free for the owner.
- **Guest view on every route (task 0491):** a guest (guest link or `view = "open"`) no longer gets an SSID, BSSID, gateway address or MAC, ISP hop, DNS server address, router model or owner note from the report, the report export, the session summary and list, the support pack (always strict; `admin` becomes `isp`), the comparison, the evidence routes (a MAC-form interface name shows its alias), `/api/status`, `/api/control`, `/api/router/audit` or `/api/advice`; the owner output is unchanged. A uevent line of a MAC-form interface name stores its alias (`eth-usb`), not its prefix.
- **Support pack MAC-form names (task 0490, ADR 0018 D5):** the incident rows, point rows, evidence list, headline, findings and incident details name a path made from a MAC (`wlx…`, `enx…`) by its kind (`wifi-usb`, `eth-usb`) at every redaction level; the evidence list shows each such path once. Admin `bundle` stays as written.
- **Guest view, IPv4 scope and MAC-form names (task 0486, ADR 0018):** a guest no longer gets the ISP hop, SSIDs, BSSIDs, the gateway address and MAC, the DNS server or the router model from `/api/status`, `/api/scan`, `/api/live` and the event lists; `note` text and `security` detail are empty for a guest; the guest event filter fails closed. One IPv4 scope rule; a lease or DNS server that is neither global nor LAN has the role `reserved` (no address). A MAC-form interface name (`wlx…`, `enx…`) gets an alias in bundles and push titles. Other routes, `/api/router/audit`, and the free text of `host_alert` and `task_restart` events: task 0491.
- **One Rust toolchain pin (task 0484):** `rust-toolchain.toml` (`channel = "1.100.1"`, `rustfmt`, `clippy`) is the one pin. `scripts/verify-changed.sh` runs in the CI image of the repository (`ci/Containerfile` with the pin, tag `linkwatch-ci:rust<pin>-<hash>`, built once when missing; `IMAGE=` still chooses another) instead of `deskd-dev-check`, and first compares the rustc of the image with the pin: another rustc stops it with one line `image rustc X, need Y` (exit 3) before any build.
- **Release review small fixes (task 0487):** the event list shows words, not the kind code, for `uevent`, `network_change`, `retention`, `log_fact`, `readiness`, `evidence_level`, `path_trace` and `pmtu` (EN, UK); a `retention` line counts deleted days and deleted evidence bundles apart, and a pass that deleted nothing says the clock state (hold, ahead; "ahead" only while age deletion runs slowly, not in a hold). Each deleted row of a `retention` event has `bundle: true` when it is an evidence bundle, under every rule (`budget` and `free_space` delete days and bundles; additive field, older events read as days). `GET /api/level` keeps the last `evidence_level` event per session and reads again only the event files that changed (path, size, modification time, inode; before: the whole events stream on each request). The statistics mark network downtime as a lower bound (`StatsBlame.network_s_lower_bound`; "at least" in the panel and the digest) when a day of the period has more outages than its summary lists (`outages_more`); storing those seconds is a daily-format change after 1.0. A `docs/LIMITS.md` row: unknown free disk keeps `deep` on. `examples/linkwatch.toml` has `internet6` and `tcp6` as commented defaults. `lw-run/src/lib.rs` is split (pure move).
- **Pack incident table and DNS words (task 0489, release quality review):** the support pack incident rows, `incidents_total` and the listed bundles come from the counted sessions only (`pack_rules::counted_episodes`), as the headline and the asks, so a busy or faulty point gives the provider no row; a router DNS failure with no provider class that answered gets the headline `dns_router_or_upstream` ("the router or the provider DNS behind it"), the line `a_dns_router_or_upstream` and a pack ask without "check the router's relay", not "check the router" (the router votes still count together against the lease votes); a router relay SERVFAIL gets the headline `dns_provider_relay`; the lease servers are "the assigned DNS servers (from the DHCP lease)" and "assigned" in the DNS counts, not "the provider's", as a lease can name a public resolver; an evidence entry that ends `no_incident` drops the live `network_caused` (index and `/api/sessions/{id}/evidence` give `null`).
- **Hop addresses only for the owner (task 0483 f1):** a view-only guest gets `path_trace` events without hop addresses in `/api/events`, `/api/sessions/{id}/events` and the `/api/live` feed; the owner keeps them.
- **Retention of evidence bundles (task 0326 round 2d, ADR 0013 D3 steps 4.2 to 4.5, D7):** with retention on, read bundles go after `bundle_max_age_days` (180) and unread ones after 365 days, also with `max_bytes = 0`; bundles over `bundle_share_pct` of `max_bytes` lose read bundles; the budget deletes read, then unread bundles after the unprotected day files; low free space deletes read bundles only. Bundles of incidents that are not network-caused go first; a bundle of today or yesterday stays. The pass reads `index.json` and the `read/<key>` marks only and deletes the bundle file; the event names the onset day and the rule (`bundle_age`, `bundle_share`, `budget`, `free_space`). Retention off: no change.
- **Trace counts, socket error codes and bundle retention (task 0483: review 0226 f4, f5, f7; review 0326 r3 f1 to f4):** each counters line of the host stream holds `host.trace_dropped` when the full trace queue dropped requests since the line before; a `pmtu` event that a socket error ended has `error` with the code (for example `permission`), and the trace log line names the code too; the kept-data line and `f_data_kept_from` name the rule of the last deleted day file, not a later pass that deleted only bundles; a bundle written today or yesterday (an outage of more than one day) is protected like one with onset today or yesterday; `index.json`, the `read/` marks and head files count in the retention byte budget.
- **Path trace (task 0483, review 0226 f2, f6, f8):** each echo of a trace waits at most 300 ms (it was 1000 ms), so 4 silent hops end `silent` inside 5000 ms and one router that ignores ICMP no longer ends the trace; an "unreachable" from the target ends the walk as `reached`; the trace gaps use the boot clock, so a step back of the wall clock does not block traces.
- **Canary mark: a host stall inside the outage (task 0481 f1):** the urgent outage alert is `not_healthy("host_stalled")` when any tick of the outage had the host stall mark, also after the proof gate; the daily summary of the outage gives the same mark.
- **Readiness of a network-change session (task 0481 f2):** a session that a network change opens writes no readiness at open; `linkwatch run` starts one new start check after the run that goes on, and the session records its level. Until then the canary mark is unknown. Until a check of the new network ends with a level, a later session switch (or the fallback after a failed switch) also writes no level of the network before and starts its own check (r1 f1); the own check takes only the level of its own run (r1 f3).
- **Canary facts (task 0481 f3, f5, f6):** the live look for host alerts reads the whole event ring (an NTP step back no longer hides one); the daily summary carries only the level of the day before its first day with data; the outage bundle reads the live readiness, as the tick.
- **Observer loops (task 0437 items 2, 9):** every loop of a run that is dropped without a stop ends (a closed stop channel is a stop); with `intervals.host_s = 0` the counters task does not start.
- **Evidence level `deep` (review 0431 r1 f9):** the host and Wi-Fi scan loops take the new period at once when the level changes, not after their current sleep.
- **UK host-stall sentence (task 0437 item 4):** names the layer in words («проблема роутера»), not by its code.
- **A `cdc_ether` / `cdc_ncm` dock stays a path; `check` lists skipped tethering links (task
  0473):** for the CDC drivers the MAC now decides: a locally administered MAC (a phone gadget)
  is skipped, a vendor MAC (an RTL8153 dock, an RTL8156 adapter on an older kernel) is a path.
  `rndis_host` and `ipheth` are still skipped by driver. `linkwatch check` gives one INFO line per
  skipped link (`tethering <name>`, its driver, and the `[[interfaces]]` line that measures it);
  a link named in the config gets no line. An LTE stick in router mode (HiLink type, `cdc_ether`,
  a vendor MAC) is now a path in auto mode too: it measures a mobile uplink; name the interfaces
  under `[[interfaces]]` to leave it out.
- **The pack says when the person must choose the recipient (task 0376):** the readiness of a
  pack to the provider has `choose_recipient` (true for a Wi-Fi-only, load-only or rogue-DHCP
  fault, or a measuring host that was not clean). The support dialog reads only this field; it no
  longer looks for the code `warn_observer_polluted`.
- **Only a listed key may be missing after an upgrade (task 0480, E5):** the session choice no
  longer fills every missing measurement key with the default of the new package. A key of the
  explicit list (today `[targets] ipv6`, added after 0.13.0; its absence equals `off` since task 0462) may be
  missing in the stored configuration; any other missing or unknown key, or a changed value
  opens a new session. A session stored before task 0462 also ends under `ipv6 = "off"`: its
  configuration has no `internet6` and `tcp6`, and these keys are not in the list.
- **An upgrade that adds a measurement setting continues the session (task 0465, E5):** the
  session choice compares the stored configuration with the defaults of this package filled in,
  so a new key with its default (as `[targets] ipv6`) no longer opens a new session after the
  upgrade. A changed measurement setting still opens one.
- **USB tethering is not a path by default (task 0471):** auto mode and hot-add skip a link whose kernel driver is `rndis_host`, `ipheth`, `cdc_ether` or `cdc_ncm` (phone tethering; a dock or adapter on `cdc_ether` or `cdc_ncm` is skipped too) and write one info line; a USB Ethernet dongle (`r8152`, `ax88179_178a`, `asix`) is still a path, and an interface listed under `[[interfaces]]` is still measured.
- **A push has no SSID and no private IPv6 address; the title header has one bound (task 0459):**
  the `evil_twin` push says "advertising our network", not the SSID (the event record and the web
  UI keep the full text). A non-public IPv6 address (loopback, link-local, ULA, 2001:db8::/32, an
  address in a /64 prefix of the host, an IPv4-mapped non-public address, with a zone id or in
  brackets with a port) reads `<private address>`; a public IPv6 address stays. The `Title` header
  has at most 256 bytes after RFC 2047 encoding (it was 180 characters before the encoding, up to
  about 1,200 bytes).
- **No live path blocks (task 0449):** `check` and the start check of the service say `NO-GO` with
  the code `no_live_path` when no monitored interface has an IPv4 address and a ping reply, from its
  gateway or from an internet target (also: only Wi-Fi with no carrier). A router that ignores ping
  does not block when the internet answers. "no interfaces found" has the same code; it said `GO`
  before. The line is `FAIL`, so `check` exits with 1. It cannot be accepted. A path with an address
  and no gateway has the new caveat `no_default_route`.
- **The start check repeats after a failed path (task 0449):** 30 s after the first run, once, when
  that run had `no_live_path` or a `FAIL` line of an interface. A path that came up late clears the
  card without "Check again".
- **One level for a silent gateway (task 0449):** the path proof of `check --deep` with no reply is
  `gateway_silent` (a caveat), not the blocking `path_isolation`, and gives one item with `check`.
  Until an exact probe exists, `--deep` also reports replies that all arrive on the other interface
  as this caveat; the `rp_filter` and ARP checks still block. `check` now pings `[targets] gateway`
  when it is set, as the run and `--deep` do. A default route of the interface that differs from it
  and does not answer still shows, also as `gateway_silent`.
- **Ethernet lines keep their code (task 0449):** `iface_missing`, `iface_no_ipv4`,
  `no_default_route` or `gateway_silent` instead of `no_wired_path`. An `accept = ["no_wired_path"]`
  no longer silences them. `no_wired_path` stays for no Ethernet interface, and for no carrier when
  no Ethernet path is live.
- **One readiness item per interface (task 0447, now stated):** `wifi_power_save` and `random_mac`
  show each interface, not one item for equal evidence.
- **A dead path no longer says GO (task 0447):** three `FAIL` lines of `check` have a readiness
  code now: `iface_missing` (interface not present), `iface_no_ipv4` and `gateway_silent`. Each is a
  caveat (`GO WITH CAVEATS`), and `[advisor] accept` can silence it. The start check of the service
  uses the same codes. An Ethernet line keeps `no_wired_path`. The fix text of these lines names the
  interface.
- **Retention of old day files (task 0326 round 2a, ADR 0013):** new `[storage.retention]` keys
  `max_age_days` and `max_bytes` (and `bundle_share_pct`, `bundle_max_age_days`,
  `daily_max_age_days` for later rounds). With no key set nothing is deleted, as before; new
  installs get `max_age_days = 30` and `max_bytes = 1073741824` in the packaged config. The store
  deletes whole UTC days of a session, oldest first: by age, then to stay under `max_bytes`, then
  while free space is below `min_free_bytes`. Today, yesterday, a future day, the newest day of the
  running session and the days of an open outage (up to 3) are never deleted. Age deletion waits
  while the clock is not in sync (timesyncd, or a chrony that answers, must prove the sync) or
  for 24 h after a clock step, and deletes at most 2 days per
  24 h while the clock is new, so a wrong clock cannot delete many days. Each such pass writes a
  `retention` event; `linkwatch check` shows the clock state and the old days kept. A
  `max_bytes` below 335544320 (320 MiB, the data that is never deleted) is refused.
- **Target network follow-ups (task 0446):** a `target network` warning of `linkwatch check` now
  makes the readiness `GO WITH CAVEATS` (new risk code `target_network`, which `[advisor] accept`
  takes); an `info` line does not. The line about the next start says that it assumes a start with
  no `--point`, `--label` or `--new-session`. A support pack of two or more sessions says which
  session a network change ended. A value that a run fills later (for example the gateway MAC) is
  now written to `meta.json`, so the next start compares it: a new router with the same address,
  subnet and Wi-Fi name then opens a new session. A continued session of an older version gets its
  targets too. The error line of a broken site file names the file once.
- **A new install makes a web token and listens on the home network (task 0440):** the first
  install writes `/etc/linkwatch/web-credentials.toml` (format v1, 0640 `root:linkwatch`) and does
  not print the token. `sudo linkwatch web token` shows it with the addresses; `--new` replaces it,
  and the service reads the new file within 2 s with no restart. `[web] listen` is now optional:
  without it, the UI listens on `0.0.0.0:8080` only when the token comes from that file, else on
  `127.0.0.1:8080`; a config with `listen` or with `[web] token` behaves as before, and an update
  makes no token file and does not change the listen address. A bad file (wrong format, a later
  `version`, other users can read it, a user other than root owns it) never stops the measurement and never opens the UI: the
  service keeps the last good token, or shows only the sign-in page, and `linkwatch check` gives a
  `FAIL` line. The UI is plain HTTP: see `docs/INSTALL.md`. An open tab whose request gets `401`
  now goes to the sign-in page, and the read-only text names that page in place of `?token=`.
  The ⋯ menu says why control is off: no token (`sudo linkwatch web token --new`), a bad token
  file (`sudo linkwatch check`), or read-only (sign in). `web token` asks the running service
  before it names an address: while the service still listens on this computer only, also after a
  second `--new`, it says that the addresses work only after `sudo systemctl restart linkwatch`,
  and it says "unknown" when no answer comes in time (task 0445). For a token file with a wrong
  owner or mode, `linkwatch check` and `web token` give the `chown` or `chmod` command, not
  `--new`, and the `--new` question names that cause.
- **Sign-in page for the web UI (task 0439):** with `[web] token` set, a person without the token
  gets a sign-in page in English or Ukrainian in place of one line of plain text. It says how a
  person with sudo on the device reads the token, has a field to paste it, and shows no data. The
  API still answers `401`. The token cookie now lives 90 days (`SameSite=Lax`, was a session
  cookie with `Strict`). A right `?token=` on a page answers a redirect to the same address
  without the token. `view = "open"` and a server without a token behave as before.
- **First screen (task 0270):** the Now view starts with one title, one plain sentence, since when
  and for how long, one next step and a path strip without numbers. Interface names, RTT, dBm and
  the report sentence are in **Details**. The open outage alert is one line in this block, not a
  separate banner. Under "All OK" the last network outage shows. A host stall marks only this device.
- **A pack with every point polluted says so (task 0414, rule M15):** with two or more sessions and
  every one polluted, the support pack headline is the new `all_points_polluted` ("Every measuring
  point was busy or faulty, so no point can confirm a network fault.") in place of "Waiting for
  enough samples". It names no layer. When only polluted points measured a cable, the "Wi-Fi-only"
  warning and the "already ruled out" cable line now say that the cable was on a busy or faulty
  point. A pack of one session and a pack with a point that is not polluted keep their headline.
- **README and INSTALL start with the internet canary user (task 0418):** the README opens with
  one sentence (device, router or internet; when and for how long), a Now view screenshot from the
  synthetic demo data and 3 install steps. Both files give `dpkg --print-architecture` and one
  download line for `amd64` and `arm64`. INSTALL says how a cable-only board joins Wi-Fi later in
  the OS and how to follow releases; linkwatch does no update check over the network.
- **The cable of a polluted point decides nothing in the support pack (task 0416, rule M15):** with
  two or more sessions, an unhealthy cable of a session with Observer Trust `polluted` no longer
  cancels a clean "Wi-Fi only" fault. When only polluted points measured a cable, the pack to the
  provider now warns "Wi-Fi-only test"; the "already ruled out" list and the method lines still say
  that a cable was measured. A pack of one session and sessions with no polluted point are
  unchanged. Also since task 0415: the "already ruled out" line for drops under load counts the
  drops of the counted sessions only, so a polluted point adds none to it.
- **DNS is asked per server class, and the DNS cause names the class (task 0224):** the one DNS
  query of each slot goes in turn to the router (the gateway, when it answers on port 53), the
  provider's servers (DHCP lease or upstream `resolv.conf`) and public servers; the query rate is
  unchanged. `[targets] dns_servers` is now the public class (default `1.1.1.1`, `9.9.9.9`), not
  the only servers asked. Samples get the optional `dns_class`, `dns_answer` and `dns_used`. Only
  a server that the host uses (the provider's, or a router that the lease names) can make
  `dns_down`; a public server and a gateway that the lease does not name are for comparison only,
  so a network that blocks outside DNS is no outage. `[targets] dns_servers` can make `dns_down`
  only when the host uses them (they are also its system resolvers); with no provider list and no
  gateway named by the lease, DNS never makes `dns_down`. A class that never answered in the
  session is unknown, not failing. After an internet outage or a restart no class streak is left. The episode counts the failed queries that opened it. A `dns` incident gets the cause
  `dns_router` (router fails, others answer), `dns_provider` (provider fails, public answers; or the router
  relay answers SERVFAIL on most failed queries) or `dns_all` (every class fails while TCP
  works). The headline, Markdown, web report and support pack name it; a `dns_router` incident
  gets the new router ask (`dns_router_check`, to the admin) instead of the ISP ask, and each DNS
  ask quotes only the times and failed queries per class of its own cause. Old sessions load and
  give the same verdicts.
- **The pack load ask and the "only under load" answer leave out a polluted point (task 0415, rule
  M15):** with two or more sessions, a session with Observer Trust `polluted` gives the support pack
  no speed-test drop (count or time) and no idle or loaded RTT, so it alone makes no bufferbloat ask
  and no "do not file a line ticket" for load. A cable that only polluted points measured no longer
  proves the provider's evening-congestion ask. A pack of one session and sessions with no polluted
  point are unchanged.
- **The pack headline and the evening answer leave out a polluted point (task 0413, rule M15):** with
  two or more sessions, a session with Observer Trust `polluted` gives nothing to the support pack
  headline (no path, outage, incident count or "loss or delay" finding), and its evening findings no
  longer cause or cancel the provider's evening-congestion ask. When every session is polluted, the
  headline names no layer ("Waiting for enough samples to classify path health"). A pack of one
  session and sessions with no polluted point are unchanged.
- **A polluted point that failed neither confirms nor denies a fault (task 0412, rule M15):** with
  two or more sessions, a point with Observer Trust `polluted` takes no part in an incident that a
  clean point saw: the comparison does not list it, does not count it, and its episodes do not join
  clean ones. So a clean local outage stays `local_only` beside a polluted point that failed, and a
  polluted point no longer makes an outage `shared_outage` or `partial_overlap`. When only one clean
  point is left, the comparison lists no incident. In the support pack a cable of a polluted point
  that failed no longer cancels a clean "Wi-Fi only" fault, and an outage of a polluted point no
  longer counts in the layer counts or asks the provider for a line ticket. The part of an outage
  that only polluted points saw, outside every outage of a clean point, stays `not_confirmed`. A
  pack of one session and sessions with no polluted point are unchanged.
- **The Now view gives the start and end time of the report (task 0402):** an open run of bad
  ticks now starts at its first bad tick, where the report episode of the same ticks starts, not
  when the debounced state turned bad (at 1 s ticks: 2 s earlier). A run that starts in or just
  before our own speed test or scan starts after it: our own test never counts as network time.
  The run stays open until the report closes the episode (more than the merge gap after the last
  bad tick), so a short return inside the merge gap shows no gap and no new start time. The
  monitor reads the classifier's outage run; its own second run tracker is gone. Verdicts, the
  report and the API fields do not change.
- **The support pack agrees with the comparison about a polluted point (task 0400):** with two or
  more sessions, a Wi-Fi outage of a session with Observer Trust `polluted` no longer makes the pack
  say "Wi-Fi only", also when its own cable stayed up. The comparison detail for a clean and a
  polluted point that failed together now says why no fault is named, not "2 of 2 observers failed".
  A pack of one session is unchanged.
- **Address types are ready for IPv6 (task 0235):** the `[targets]` addresses and the probes take
  both families as a type. ICMP and DNS probes stay IPv4 only; `targets.tcp` accepts IPv6, as before. An IPv6 address in `gateway`, `isp_hop`,
  `internet` or `dns_servers` stops the start with an error that names the key (before: a parse
  error). Recorded sessions and the API do not change.
- **The Now view counts only network-caused incidents (task 0401):** it uses the same rule as the
  report, the Markdown file and the support pack. An incident that the analyzer could not attribute
  (inconclusive) is not listed or counted there any more after it ends (while open, the monitor origin of the run counts). The report API sends `network_caused` and
  `load_provoked` for each episode.
- **The documents match the product (task 0312, 1.0 R3):** CI now fails when a threshold quoted in
  `docs/INCIDENT-ATTRIBUTION.md` differs from its constant (`tools/check-thresholds.py`; hidden
  `<!--lim: NAME-->` markers). `docs/UI-DESIGN.md` marks each section as built or historical.
  `docs/FEATURES.md` also lists `GET /api/limits` and the theme choice. No code behaviour changes.
- **The best path decides "almost nothing was measured" (task 0398):** the 5% limit of
  `little_measured` now compares the best single path (its ticks with link and an address over the
  longest time that any path was seen), not all paths together. A good cable beside many paths with
  no carrier no longer reads as "almost nothing was measured", in the report, the support pack and
  the Sessions list (sessions closed before this change keep their verdict). When every path is
  under 5%, the headline stays `little_measured`, also for an adapter that a restart found late.
- **The report names what linkwatch cannot see (task 0313):** `docs/LIMITS.md` is the one list of
  known limits. The Markdown report and the support pack (EN and UK) now add a line under the
  session limits when only one path measured, and when the session is longer than 30 days. The line
  is a note: no verdict or headline changes. The web report view does not show it; the support
  dialog and the Markdown download do.
- **One debounce rule for the shown state and the on-time state (task 0394):** `classify::Debounce`
  in lw-core is the one debounce of a path; `PathClassifier` and the on-time view of the live hold
  use it, so an edit of one copy can no longer make the on-time verdict differ from the shown verdict
  and lose the urgent alert after a stall. The stall oracle keeps its own copy on purpose; a CI test
  fails when the two differ. New named oracle rows C17-C22 (the must inputs of the 0371 reviews). No
  verdict or alert time changes.
- **A polluted observer cannot deny a failure (task 0399, M15):** a point with a `polluted` Observer
  Trust that stayed up is no witness. Compare no longer lists it as unaffected, does not call a clean
  point's outage "local" because of it, and does not change that outage's cause. When one clean point
  failed and only polluted points stayed up, no concurrent incident is listed. The cable of a polluted
  observer no longer makes an outage "Wi-Fi only", in compare and in the support pack. `caution`
  changes nothing.
- **The Now view and the report blame a driver reset by one rule (task 0393):** the open run of a
  path is the observer's only when a driver reset came near the first bad tick of that run, with the
  report's window. A reset or a pulled adapter some seconds into a real outage no longer moves the
  run from network to observer, and a change from one bad state to another no longer drops the
  reset of its start. A configured adapter that is absent and takes no part in the verdict makes no
  row. The page asks for the status again only while a listed run is open.
- **Compare does not trust a polluted observer (task 0222, M15):** an incident that only observers
  with a `polluted` Observer Trust saw is "not confirmed" (`not_confirmed` in the JSON and Markdown),
  no comparison finding counts it and it corrects no cause. A polluted point is not ranked best or
  worst; its row says "not ranked" (new field `not_ranked`) in the compare view, the Markdown report
  and the support pack, and keeps its measured numbers. With no clean observer the comparison has the
  new field `blinds` ("no clean observer") and names no worse point and no network fault.
  `caution` changes nothing.
- **After a host stall, an urgent outage alert needs proof from the ticks on time (task 0371):**
  until `debounce_ticks` good ticks on time follow a late tick, the urgent alert goes only for the
  layer that the ticks on time alone show for `alerts.min_outage_s`, with more evidence ticks than
  late ticks. A layer that late ticks made (for example `router_problem` while only the Wi-Fi
  fails on time) sends no outage alert. With no late tick, alerts come as before. The live verdict,
  the stall mark, the headline, the report, the support pack and the web UI do not change.
- **A quiet channel makes no busy anomalies (task 0198):** a "channel busy %" minute below 20 % is
  not listed, however quiet the channel usually is. Peaks of 20 % and more are listed as before.
  RTT and signal anomalies do not change.
- **No empty hourly table in the Markdown report (task 0199):** an interface with no hour rows (for
  example a cable that never had link) gets no "Hourly profile" section.
- **Wi-Fi-only needs the cable up at that time (task 0388):** the support pack counts a Wi-Fi
  outage toward a Wi-Fi-only fault only when no cable of any session failed at that time and a
  cable was measured, with no outage, for the whole outage. A Wi-Fi incident (`wifi_problem`, also
  one that a session on the same network corrected) counts only when no cable failed at that time.
  Before, a cable that failed at the same time still gave "do NOT file an ISP ticket".
- **One printed dBm rule in the web UI and the findings (task 0361):** the report signal tile, the
  session compare table and the `f_iface_sig` finding print a signal near the weak limit as
  `verdict::printed_dbm` does (-74.6 dBm prints as -74.6, not as the weak -75). The compare table
  shows "–" hours for a session without a span and the real observer incident count of a session
  without ticks. The Wi-Fi weak advice action names the weak limit. The busy-channel finding and
  the attribution busy limit read the shared limits (`BUSY_CROWDED_PCT`, `BUSY_CONGESTED_PCT`);
  their values do not change.
- **The support dialog warns first (task 0279):** when the pack says that the provider is the
  wrong recipient (it redirects a Wi-Fi-only or other local fault, or warns that the measuring host
  was not clean), the dialog opens with no recipient chosen, the warnings above the controls, no
  ticket text, and copy and download off until the person chooses a recipient. Other packs open
  for the provider as before. Mockup and screenshots: `docs/design/support-warn-first*`.
- **Stale data is not shown as live (task 0269):** when no status and no live record came for
  60 s (the monitor or the link to it stopped), the header pill, the hero and the live session row
  lose their colour, the hero says when the last data came and that it shows the state at that
  time, and "Switch point" and "Start a measurement" are disabled until data comes again. A path
  that is bad now is listed under "Recent incidents" while it lasts (the report lists an episode
  only when it ends), except in the stall view. A session without samples says that the monitor
  recorded none; only a session younger than one minute says that the report comes after the
  first minute. While data is stale, no bad path is listed as still open.
- **Support pack asks count what they quote (task 0176):** the ISP, router and DNS asks are built
  from one list of incidents with their times (`pack_rules::AskEvidence`): the count in the text is
  the number of incidents in it, and the shown times are the first 5 of it. The text of the
  committed golden packs does not change. A line episode inside an incident named by another layer
  no longer makes the ISP ask name the access line with "1 outage" and no line incident.
- **Ukrainian plural in the pack asks (task 0373):** a Ukrainian ask with a count uses the form of
  that count ("1 збій", "3 збої", "5 збоїв"; also "раз/рази/разів", "стіни/стін" and the others).
  English does not change.
- **Own traffic and the router answer (task 0372):** the analyzer's copy of the classifier's loss
  window is now the classifier's own window type, and a lost router probe of a heavy own-traffic
  tick counts only while a tick in that window answered the router. Before, one router answer early
  in a run was enough: a router that stopped answering ICMP later made every lossless heavy tick
  hide up to 30 s of real Degraded time, so a real loss run could lose its `f_degraded` finding. A
  heavy tick that loses the router probe just before the first router answer of a run now counts
  too.
- **Speed test marks only its own interface (task 0354):** a sample gets `speedtest_active` only
  on the interface that our speed test loads. Before, every path got it, so a real outage on the
  other path in the same window counted as our own activity (no network episode). Sessions
  recorded before keep the flag on every path. The field and the format do not change.
- **The live view says when the measuring host stalled (task 0364):** while the live verdict can
  come from a stall of the measuring host (its ticks started late or ran long), the header pill,
  the hero, the session list, the report tab and the live headline say "Measuring host stalled"
  (warn tone) and name the layer only as "not confirmed as a network fault". The advisor shows
  `verdict_host_stalled` in place of the layer item, and the router in the topology is not red
  from that verdict. `/api/status` adds `host_stalled`; the `verdict_change` event adds the
  optional `host_stalled` (absent is false; older readers ignore it). A good verdict shows no
  caveat. The alerts do not change.
- **UI limits from the server (task 0347):** the web UI reads its colour limits and the numbers in
  its tips from `GET /api/limits`, which sends the Rust constants; it keeps no copy of them. The
  colours and the texts do not change. Until that answer arrives, a number has no colour and a tip
  shows "…" in place of a limit.
- **Support pack availability band (task 0348):** a measuring point is "Good" from 99.9 %
  availability, as in the web UI (owner, 2026-12-07). Before, the pack said "Good" from 99.8 %,
  so a point at 99.85 % was "Good" in the pack and not good in the UI; it is now "Degraded".
  No other pack text changes (the pack rules moved into the core, task 0349).
- **Support pack Wi-Fi-only fault (task 0298):** a Wi-Fi outage shows a Wi-Fi-only fault only when
  a cable was measured at that time and the gateway did not answer over the radio. Before, a
  Wi-Fi outage after the cable session ended, or one with the ISP hop, the internet or DNS down
  (the gateway answered), made the pack say "do NOT file an ISP line outage ticket" and send the
  ticket to the landlord. A pack of one session, or of Wi-Fi only, does not change.
- **The outage alert says the headline and the blame, in English or Ukrainian (task 0420):** the
  ntfy alert no longer sends a code ("linkwatch outage: wifi_problem"). Its title names who is to
  blame ("linkwatch: network outage", or the measuring host for a host stall), and its body has the
  headline sentence of the live verdict, the blame and how sure, and how long the outage lasted.
  The recovery names the sentence of the alert. The new optional key `[alerts] lang = "en" | "uk"`
  (default `en`) sets the language. The words come from one live-only rule (`verdict::live_only`)
  that the report headline also uses; the tick builds no report. The Ukrainian headline words moved
  from the support pack to `verdict::text`, without a change. The web UI shows the open alert as a
  banner on the Now view and each alert and recovery in the event list: what the run decided, in
  the UI language (`/api/status` `outage_alert`, `/api/events` `alerts`; the last 20, empty after a
  restart). The web is its own alert channel: it shows the alert also with `[alerts] enabled =
  false` and when the ntfy cooldown drops the message. A host-stall alert keeps its own key and still names the host, not the network.
- **A live single path that fails is no longer "clean" (task 0420):** with one measured path that
  fails now and no network incident in the session, the headline said "Monitoring a single path
  cleanly". It now says `single_failing` ("The one measured path is failing now; with one path the
  failing layer cannot be named."), in the web report, the Now view and the alert.
  A report without a live verdict is unchanged.
- **The pack method line names a polluted cable (task 0436):** when only busy or faulty points
  measured a cable, the first method line of the support pack says "(on a busy or faulty point)"
  after the wired Ethernet monitoring, in English and Ukrainian.
- **"Other network" and "DHCP server changed" say when every point was busy (task 0436):** in a pack
  with every point polluted, these two headlines keep their place and end with ", and every point
  was busy." in English and Ukrainian. They name no layer.
- **ntfy shows the alert as text (task 0437, item 1):** an alert is sent as the plain text of the
  alert in the request body, with the title in the `Title` header (UTF-8, as it is), `Priority` and
  the bearer token as before. ntfy shows the body as the message, so the alert is readable on a
  phone. The body is no longer a JSON object, so a webhook that parsed the old JSON no longer
  works: alerts go to the web UI and ntfy only (owner, 2026-12-08). A title that is empty after
  control characters are removed has no `Title` header.
- **The UI demo data gives no point more measured time than its target (task 0436):** the demo
  plan no longer shows "6.0 h of 2.0 h". The data is synthetic only.
- **A pack where only busy or faulty points measured no longer says "No path was measured" (task
  0453):** when some point is busy or faulty and measured, and the other points have no data, the
  pack headline says "Only busy or faulty points measured; the other points measured nothing."
  (new headline code `only_polluted_measured`, in English and Ukrainian, also in the web UI). It
  names no layer and blames no network. A pack with data on a clean point, with every point
  polluted, or with no point keeps its sentence. The method line facts moved into a small struct
  in the code (no change in the text).
- **One time format in the web UI (task 0453):** the English UI shows times as 24-hour ("14:05",
  "14:05:09"), as the chart labels and the Ukrainian UI already did; before, English text showed
  "2:05 PM". One function (`fmtClock`) makes the clock for the text and the chart labels. Owner
  decision D9 (coordinator default); this change is one commit and can be reverted alone.
- **New README screenshot of the Now view (task 0453):** made from the synthetic UI demo data
  (scenario `wifi-weak-signal-incident`) with 24-hour times and "6.0 h of 8.0 h". No real network
  data.
- **One audience type and one severity type in the support pack (task 0176, arch review 10 S2):**
  `lw_core::pack_rules::Audience` and `Severity` are the pack's own types; `lw-support-report`
  re-exports them and its copies `SupportAudience` and `AskSeverity` with the mapping between them
  are gone. The JSON of a pack, the `--audience` flag and the generated TypeScript names
  (`SupportAudience`, `AskSeverity`) do not change.
- **A push shows no MAC and no private address; a non-ASCII title is RFC 2047 (task 0456):** the
  ntfy alert (a security alert most of all) now reads `<mac>` for a MAC address and `<private
  address>` for a non-public IPv4 address (RFC 1918, loopback, link-local, CGNAT, documentation);
  the detector code, severity, interface and role words ("gateway", "DHCP server", "BSSID") stay,
  and so does a public address. The full text stays in the event record and the web UI. A title with
  non-ASCII characters goes as RFC 2047 base64 words (ntfy decodes them since v2.4.0), split at 45
  bytes of text; an ASCII title is unchanged. This replaces "UTF-8, as it is" in the task 0437
  line above. The docs now say ntfy only (no JSON webhook); the config key keeps the name
  `webhook_url`. Tests: a gateway that stays reachable with the same MAC across a gap writes no
  record, and a duplex file that cannot be read is not `not_seen`.

### Removed
- **Agent guard hooks:** `.claude/hooks/guard.sh`, `guard_git.py` and `guard-edit.sh` are removed
  (owner, 2026-12-06). Agent tool calls are checked by the Claude Code permission classifier, the
  `permissions.deny` rows (force push, `.env`) and green CI with lefthook.
### Added
- **`check` names the measured network (task 0442, round 3):** one `target network` line per
  interface (Wi-Fi name, gateway, subnet, whether the gateway MAC is known), and one that says if the
  next start continues the last session or opens a new one. It warns when two interfaces are on two
  networks and when a VPN has the default route. A new line level `info` needs no action.
  The report of a session that a network change ended names the path and the time (a finding in
  Markdown, the web UI and the support pack).
  `docs/INSTALL.md` says to keep auto-connect on for the target Wi-Fi only.
- **Target network in the session format (task 0442, round 1):** `meta.json` can hold `targets`,
  the network of each path at session start (gateway IP, gateway MAC, subnet, SSID), and the events
  can hold a new kind `network_change` (path and rule step only, no value). One pure rule,
  `lw_core::target_network::same_target`, decides "the same network": SSID first, then gateway MAC,
  then gateway IP and subnet; a field with no value never splits. Nothing writes or reads the new
  fields yet (rounds 2 and 3). Old sessions load as before.
- **A different network opens a new session (task 0442, round 2):** at start the monitor reads the
  network of each path and stores it in `meta.json` `targets`. A restart continues a session only
  when no path is on a different network; the new session gets one note that names the old one.
  During a run, two different reads in a row (5 s apart) of one path end the session with stop
  reason `network_changed` and a `network_change` event, and a new session opens at once with the
  same point, label and note. An unknown read (path down, MAC not yet known) never splits, and a
  session from before 0442 continues as before. The rule now treats an IPv4 against an IPv6-only
  gateway as unknown, reads the gateway MAC as 6 octets (broadcast and placeholder text unknown),
  reads the SSID of Wi-Fi paths only, and compares the subnet as its network address.
- **The measuring host's own faults are recorded during the run (task 0424):** the kernel's device
  events (`uevent`: USB and network add, remove, bind, unbind) come as the new `uevent` event, with
  the driver and interface name only. When the kernel removes the interface of a monitored path,
  the session gets the `driver_reset` host alert (cause `gone`) at that time. The alert of the 1 s
  tick stays, so one re-plug now shows two alerts; the report counts the first one, and takes it as
  the cause of an outage that began up to 1.5 ticks before it. The 10 s `counters` record gets the radio switches (rfkill), power supplies,
  CPU clock and thermal throttle events, whether a VPN or tunnel is up and carries the internet
  traffic, and each 60 s the PCIe bus errors of the network cards. A source that cannot be read is
  listed in `not_seen`. No verdict changes. `check` now also lists a tunnel that it finds by its
  interface type, whatever its name, and no longer one with a device behind it.
- **Link and host counters are recorded during the run (task 0422):** every 10 s the session gets a
  `counters` line on the `host` stream. Per path: carrier changes, receive and transmit errors and
  drops, CRC errors, link speed and duplex. For the measuring host: ICMP input errors, TCP
  retransmits, UDP receive buffer errors, softnet drops, OOM kills, swap in and out, and the CPU, IO
  and memory stall time (PSI). Counters are changes since the read before; a source that is not there
  is unknown, never 0, and is named in `not_seen`. No verdict, report or UI view changes, and older
  versions skip the lines. `check` reads the same sources with the same code.
- **The DHCP lease is recorded, and a change of it (task 0425):** the lease files of
  systemd-networkd, the NetworkManager internal client, dhclient and dhcpcd are checked every
  10 s and read only when they change. The new event `dhcp_lease` gives the lease start, lease,
  renewal and rebinding times, the role of the server and of each DNS server (`self`, `gateway`,
  `lan`, `public`) and what changed (server, own address, DNS list); a renewal gives no event.
  It stores no host name, domain, MAC or LAN address; a public server address is stored. No lease
  file, no permission or an expired lease (dhclient only: its file states the start) is stored as
  "not seen" with the reason. A
  current NetworkManager keeps only the own address in its file, so there the server and the DNS
  list are unknown; its state directory is often closed to the service user. Verdicts do not
  change.
- **IPv6 data shape is fixed as additive (task 0314, ADR 0012):** IPv6 results will be new optional
  fields of the same sample (`gw6`, `net6`, `tcp6`, `dns6`, `state6`, `link.ipv6`,
  `link.gateway6`), so sessions stay format version 1 and older readers load them. IPv4 verdicts
  do not change; broken IPv6 with working IPv4 gets its own finding (`f_ipv6_broken`). Docs only.
- **Compat snapshots of stored sessions and the web API (task 0309):** a test fails when a field of
  a session file or of an API type is renamed or removed (`testdata/compat/session-fields.txt`,
  `testdata/compat/api-fields.txt`). A new field needs one added line.
- **A committed one-path golden session (task 0310):** `testdata/golden/one-path-wifi` pins that
  one Wi-Fi path names a layer only with the gateway evidence of its episode (ADR 0010).
- **The report names a dead DNS server (task 0370):** a server that answered none of at least
  10 queries, while another server answered, is a finding (`f_dns_server_dead`) in the report,
  Markdown, support pack and web UI, in English and Ukrainian. A lost query counts only when the
  path reached the internet, so an outage of the line names no server. The verdict, episodes,
  incidents and alerts do not change.
- **UI demo harness:** `node scripts/ui-demo.mjs --scenario <name>` serves the built web UI with
  synthetic data and no daemon or Rust build, for screenshots (`docs/ui-demo.md`). Four
  scenarios: healthy, weak Wi-Fi signal, host fault, one path. No product behaviour change.
- **Session format rule:** `docs/CONTRACTS.md` states how stored sessions change (new fields are
  optional; a renamed field needs a version step). A line written by a newer linkwatch (format
  version `v` above 1) is no longer read as if it were version 1: it is skipped, and the report
  names it apart from malformed lines (task 0237). Every reader applies this rule (task 0328): a
  newer line that renamed a field is named as newer, not as malformed; the line limit of long
  sessions does not count newer lines, so after a downgrade the readable lines are kept; and
  `/api/sessions/{id}/events` and `/api/minutes` add `newer_lines`.
- **Kernel link events with millisecond times (task 0421):** each session records the rtnetlink
  changes of the monitored interfaces as `rtnl` events: link up, down, added and removed; own
  address added and removed; default route set and removed; gateway neighbour reachable and
  failed. A carrier loss shorter than the 1 s tick is now seen. No address is stored; the gateway
  MAC is stored only as a hash with a random key. A rate bound (60 at once, then one each 10 s)
  and a socket overflow leave a `gap` mark. When the listener cannot start, one `not_seen` event
  says so. No verdict changes. The web event list shows these events by their kind name only.

### Fixed
- **One clean path advises by its role (task 0294):** `single_clean` and `single_load` no longer
  say "connect Ethernet" when the one measured path is Ethernet (or another non-Wi-Fi role). That
  path gets "add a second path to tell a fault of this path from the line" (EN, UK); a Wi-Fi path
  or one of unknown role keeps the cable advice. The headline has a new arg `advice`
  (`cable` | `second_path`); the codes do not change. The support pack, its Markdown and the web
  page follow.
- **Review follow-ups of 0261, 0476, 0152 and 0477 (task 0478):** the one-path router caveat in
  an incident row of the support pack no longer takes one of the 3 evidence details (a third
  context message or a DOCSIS note was dropped). A right token on `/pair` keeps `lang` in the
  redirect, so the pairing page stays in that language. `docs/LIMITS.md` says why the report of
  one session and a pack of 2+ sessions can name a different cause for a one-path outage. Tests:
  the F4 slow client uses a small receive buffer, the F2 HTML sink list is longer, and typos skips
  the generated `pack-hashes.txt` files.
- **Journal reader: no host fault lost (task 0476):** after a hot add the reader opens again only
  after a poll that reached the tail, so a firmware restart in an unread backlog is still read.
  The repeat window is fixed: a crash loop gives a fact and a `driver_reset` each 10 s, not only
  the first. Every step that reads nothing counts toward the back-off, for any scan time.
  `wlo1: firmware crashed` (no device field) is now a restart of the monitored `wlo1`; 7 more
  drivers whose name ends in a digit (`sky2`, `b44`, ...) keep their `driver`.
- **Journal reader: hot-added paths and the back-off (task 0474):** the journal task now opens the
  reader again with the new interface list when a path is hot-added (before, its units and device
  were not in the filter). A step that reads nothing before its wait ends now counts as empty, so
  a slow scan of many journal files also backs off to one scan a second. A USB crash gives one
  `driver_reset` alert, not two; an interface name is no longer stored as `driver`.
- **No token in the URL of the sign-in page (task 0477):** `GET /signin?token=` (and `/pair`)
  now answers 303, so the page is never shown at a URL with the token and its 2 s status poll never
  sends the token in `Referer`. A right token signs in and opens `next`; a wrong or empty one goes
  to the same address without it (language and `next` stay), with no cookie.
- **Browser sign-in on plain HTTP (task 0475):** pages now send `Referrer-Policy: same-origin`
  (was `no-referrer`), so a browser on `http://` posts the sign-in and pairing forms with the real
  `Origin` instead of `Origin: null` without `Sec-Fetch-Site`, and is no longer refused with 403.
  No `Referer` goes to another origin; `Origin: null` stays refused without `Sec-Fetch-Site: same-origin`.
- **The session list gives the report's availability (task 0261):** when the web has built the
  report of a session, `/api/sessions` shows its number: observer ticks left
  out and every run of a restarted session counted. Before, it showed `summary.json` (last run
  only, observer ticks counted). One rule in `lw_core::analyze::availability`. `summary.json`
  writes `null`, not `0.00`, when no path was measured (task 0297 item 1). The Markdown report and
  the support pack row of a one-path layer say that the router itself is not excluded.
- **Browser sign-in no longer refused (task 0468):** the sign-in page sends `Referrer-Policy:
  no-referrer`, so a browser posts the form with `Origin: null`. `same_origin` now accepts `null`
  only with `Sec-Fetch-Site: same-origin`, for sign-in, pairing and the JSON POSTs; every other
  refusal stays.
- **One "not seen" per run for the event listeners (task 0463):** when the rtnetlink or uevent
  listener cannot open, it now says `NotSeen` / `not_seen` once for the run. Before, each hot-added
  path (task 0457) reopened the listener and added one more mark.
- **A push redacts an IPv4 address or a MAC after a colon again (task 0464):** `upstream:192.168.1.1`,
  `bssid:02:00:00:00:00:09` and `gateway:fe80::1` read as role words; only the IPv6 scan may start at a `:`
  (0459 review f1).
- **Almost nothing measured is not "healthy" (task 0390):** when the report has no episode and its
  paths had link and an address for under 5% of the ticks that were seen (all paths together), the
  headline is the new code `little_measured`, with verdict `unknown`, in the web, JSON and Markdown
  reports and the support pack (EN and UK). The Sessions list gives such a run "Unknown", not
  "All OK" (sessions closed before this change keep their verdict). Before, one minute of cable
  link in a 20 h run read as healthy. A failure keeps its own sentence and verdict.
- **The Now view counts only network runs (task 0379):** the monitor sends per path the open run
  of bad ticks with its origin (`open_run` in `/api/status`: `network`, `observer`, `own_load`,
  `not_in_verdict`). The Now view lists a network run as an open incident and counts it; a run of
  our own speed test or scan, or of the measuring host (host stall, driver reset, interface gone),
  is a neutral row and is not counted; a path out of the verdict (a cable never plugged in) is not
  listed. A change of origin starts the run again, so an outage that goes on after our speed test
  is listed from the end of the test. Before, every bad path was counted as a network incident.
- **No measured path is not "healthy" (task 0383):** when no interface had link and an address for
  the whole session, the headline is the new code `nothing_measured` ("No path was measured: ..."),
  with verdict `unknown`, in the live view, the JSON and Markdown reports and the support pack (EN
  and UK). Before, it said that all monitored paths were healthy. A live verdict that names a
  failure keeps its own sentence.
- **A Wi-Fi outage without a router answer can be a Wi-Fi-only fault (task 0375):** one Wi-Fi path
  with `isp_down` or `wan_down` and no proof that the router answered (ADR 0010) now counts for the
  Wi-Fi-only fault of the support pack, when a cable of another session on the same network (`Same`
  or `Likely`) was measured at that time. Before, the state alone placed such an outage beyond the
  radio. So a router that never answers ping could not give a Wi-Fi-only fault for these outages.
  With an unknown network such an outage still counts for nothing. `dns_down` and a proven outage
  count as before.
- **Support pack rules count the incidents that the asks quote (task 0380):** which asks apply and
  the Wi-Fi-only and load-only faults now come from the same incident list of the final episodes as
  the count and the times in the ask text, not from the counts of the report. Before, a one-path
  correction that moved one episode of a larger incident could drop the provider ask for line
  outages and tell the reader that only Wi-Fi failed.
- **Loss window of a session without a run id (task 0378):** the analyzer sizes its copy of the
  loss window also when the run id is empty. Such a session counts no `degraded` tick after a heavy
  own-traffic burst with loss, as a named run does. No writer makes an empty run id now.
- **Own traffic bursts no longer give a Degraded finding (task 0358):** the path classifier keeps
  the host's own heavy-traffic ticks in its 30-tick loss window, so a 2-tick burst with partial
  loss marks the path `degraded` for about 30 s after it. The analysis (report, Markdown, support
  pack; full load, live session report and `--reclassify` alike) now counts no `degraded` tick
  while such a heavy tick with loss is still in that window. Before, three such bursts 40 s apart
  in a 10-minute session gave a network "degraded 12 % of the time" finding. Loss on idle ticks
  still gives the finding. The live path state and its state changes do not change: they still
  show `degraded` for about 30 s after a burst.
- **A flapping outage with sparse late ticks sends its urgent alert (task 0363):** when the paths
  fail and recover in turn on time and the host is late now and then, each late tick opened a
  settle window that reached its cap: the outage got the host-stall mark for ever and no urgent
  alert went. Now evidence ticks of the shown layer inside the window (on time, a path without
  our own activity is bad), also with good and late ticks between them, confirm the outage again.
  This needs no stall mark set; with the mark, the old rule (evidence ticks in a row) stays.
- **An outage whose layer changes still sends its alert (task 0362):** the outage alert counts
  `alerts.min_outage_s` from the start of the bad run, not from the last layer change. Before, an
  outage whose layer changed every few seconds (for example router, then upstream) sent no alert.
  The alert key still names the layer of the tick that sends it.
- **The tick after a long probe run is late in the path classifier too (task 0357):** the live
  classifier and `--reclassify` treat the tick right after a long tick (overrun, and the next tick
  more than 1.5 ticks later) as late, as the live hold and the analysis already did. Its lost DNS
  query, its loss and its failure no longer count in the DNS memory, the loss window or the
  outage evidence. Before, two freezes whose next ticks lost a DNS query made the next healthy
  ticks `dns_down` (live `Dns` verdict without the stall mark), and partial loss after freezes
  made them `degraded`. The episodes of the analysis no longer count such a tick as gateway
  evidence or as a tick that names the episode state. The tick length is no config key.
- **Live outage hidden or blamed on the host (task 0343):** a real outage that shows on time no
  longer turns `host_stalled` (no urgent alert) because of sparse late ticks. `debounce_ticks`
  failures on time in a row confirm it: late ticks and ticks of our own scan or speed test then
  hold it, and the outage time does not start again. Two late ticks 5 s apart, or one late tick
  every 5 s, inside an outage kept the stall mark for ever. The outage shows on its
  `debounce_ticks`-th failure on time also after a stall (before: `2 * debounce_ticks - 1`). The
  urgent alert goes only on a failure on time without our own activity; a late tick, a failure of
  our own scan or a good tick after a stall never sends it. A long stall (more than 5 late ticks
  in a row) still gets the mark. Live monitor only: no stored field and no report changes.
- **Compare, support pack and signal text (task 0352):** a Wi-Fi signal just above the weak limit
  (for example -74.6 dBm) is no longer printed as "-75 dBm" in the reports; it keeps one decimal.
  The compare Markdown shows the observer incidents of a session with no measured time, and "no
  data" for its hours. The provider ask no longer says "on the one monitored path" when only some
  of its outages came from one path.
- **Host freeze blamed on the network (task 0350):** the late-tick suspect (`overrun`) now
  explains the wall time of each late tick (the monotonic gap from the line before it, at least
  one tick, at most 3.5 ticks; a wall-clock step adds nothing), not one tick each. A 2.8 s host
  freeze in a 2-tick outage at a 1 s tick was `host_and_network`; it is now an observer
  incident. Bad ticks on time after a long freeze stay network evidence.
- **Pulled adapter during a real outage (task 0334):** an "interface gone" alert has the exact
  time of the reset, so it explains an outage only when it comes at most 1.5 ticks after the
  outage began. Before, it had the 5 s window of an index change: a USB adapter pulled 3 s into
  a real access-point outage made it an observer incident, and the outage left the network
  totals. The `host_alert` event has a new optional field `cause` (`gone` or `index_change`);
  session files written before have none and keep the 5 s window.
  A channel change that only the station poll saw is now the last network cause: a no-address
  episode names DHCP first (review of 0305, f10).
- **Review 9 follow-ups (task 0305):** a Wi-Fi channel change that only the station poll saw
  (the listener was down) shows the channel-switch hint again; it is still no access-point
  evidence, so it does not raise the confidence or excuse the host. The adapter reset line no
  longer says "Wi-Fi driver": the same alert comes for a wired or a pulled USB adapter.
  A Wi-Fi 7 MLO connect without the AP address is no longer a roam to "no AP"; the poll
  reports the roam or the reconnect.
- **Host stalls count once, and their RTTs leave the statistics (task 0304):** the tick after a
  long tick is no longer flagged `overrun` when only the long tick delayed it and its own probes
  ran on time (a stall after the long tick still flags it); so the overrun share no longer
  doubles. A failure on the tick right after a long tick (its start more than 1.5 ticks after
  the last one) still counts as the host's (recovery from the freeze), in the report (episode,
  stall and own-load masks) and in the live verdict. The RTTs of an overrun tick and of the
  tick after a long tick (they include the host's freeze) no longer go into the per-hour,
  per-band and under-load percentiles or the anomaly minutes. With a 5 s tick (Light profile) one or two skipped ticks
  keep their real interval for the own-traffic rate (the limit is now the larger of 10 s and 3.5
  ticks), so the rate is no longer doubled.
- **One path never blames the provider from one or two ticks:** after our own 45 s speed test or
  15 s scan, one answered tick beyond the router proved the internet layer in the report and
  removed the weak-signal warning. A layer now needs at least the debounce (3 ticks by default,
  never fewer than 3) of bad ticks that are not our own activity, and our own scan can no longer
  turn an internet outage into a line verdict in the report. The live verdict and the report
  now count this evidence with one counter, and a cable without link no longer stretches a live
  outage (it did not in the report). ADR 0010, tasks 0316, 0318.
- **A cable that lost link with an outage stays a witness after a restart:** the report merged
  the span without link of a cable across a restart and lost the time of its last carrier, so a
  Wi-Fi outage with the cable down at the same time named the internet (or another layer beyond
  the router) instead of "only one path failed", while the live loop said the latter. A span
  without link now ends at a new run (task 0324).
- **Events keep the time they happened when the disk is slow:** the writer stamped each line
  when it wrote it, so after a slow fsync a host event (carrier loss, clock jump, driver reset)
  could get a time seconds late and miss the 5 s window that ties it to an outage. Each line now
  keeps the wall and monotonic time of its send. The format does not change (audit F5, task 0287).
- **Every live surface shows the one-path router caveat at the same time:** four rules decided
  "one path", so Ethernet alone next to a Wi-Fi adapter that never associated got the caveat in
  the alert but not in the advice or on the page, and Wi-Fi alone after an unplugged cable got it
  in the alert but not in the headline. Now the monitor decides it once per tick
  (`LiveSnapshot::verdict`, a `LiveVerdict`) and every surface reads it; `/api/status` adds
  `router_not_excluded` (ADR 0010, task 0317).
- **The `.deb` service unit names the installed documentation:** its `Documentation=` line
  pointed to `/usr/local/share/doc`, but the package installs under `/usr/share/doc`. CI and the
  release now check each `.deb` (`packaging/check-deb.sh`: paths, modes, conffiles, version).
- **A release is never replaced, and needs green CI:** a manual start of `release.yml` uploaded
  over the release of the `Cargo.toml` version. Now only a pushed `v*` tag publishes, an existing
  release stops the run, and the commit must have a green CI run. Rollback steps:
  `docs/ops/release.md`.
- **One Wi-Fi path names the failed layer, only with proof (ADR 0010):** a session with one
  path always said `single_path`. Now each episode counts its bad ticks in which the router
  answered (gateway or an internet target by address). With at least 95 % of them, one path
  names the line, the internet, upstream or DNS, live and in the report, by one rule
  (`classify::verdict_of`). A gateway that never answers, a run that starts inside an outage
  and a mixed episode (80 % `wan_down` + 20 % `lan_down`) still give `single_path`. The paths
  that took part decide "one path"; an unplugged cable is no second path. Every surface says
  "With one path, the router itself is not excluded.": the headline (new codes `single_line`,
  `single_internet`, `single_upstream`, `single_dns`), the support pack (EN, UK), the live
  sentence and the alert, the advice `verdict_one_path` and the ISP line ask (no "every
  monitored path"). A concurrent session on the same network that stayed up turns such a layer
  into a Wi-Fi (or wired) fault; a one-path DNS failure stays DNS. A weak or busy radio blinds
  nothing in an episode with that proof (task 0284); without it the blind stays.
  `single_path` now loses every headline tie (task 0299). The live evidence follows the
  analyzer's episode: it ends after more than 5 s without a bad tick (not at the debounced
  recovery), and ticks of our own speed test or scan are no evidence. A path that failed and then
  lost link in the episode still makes it "not one path". Only a network-caused episode is
  corrected by a concurrent session, and a cluster of DNS failures is never a local Wi-Fi
  incident. The upstream advice title no longer says "every path".
- **All paths ask the same DNS server in the same second:** each path had its own DNS server
  list, so in the same second Wi-Fi could ask a dead per-link server while the cable asked a
  working global one, and the live verdict blamed Wi-Fi. Now all paths ask the same server in a DNS
  tick. Without `[targets] dns_servers` the list is the per-link servers that all links have, else
  all per-link servers, else the global list. A dead server that every path asks gives the DNS
  verdict. A dead server among working ones fails every other DNS tick only, so it is not
  reported. The DNS result records the server asked (`server`, optional; old sessions load).
  Known limit: paths on different networks share no server; each path then also asks the servers
  of the other network, and a failure there can still name a path.
- **Compare names no unmeasured session best or worst:** a session with no measured time showed 0.00 %
  availability in the rows and the Markdown tables, and could be the worst point. It now shows "no data"
  (web: "немає даних"), and "Best vs worst" reads measured points only. The support pack ignores the span of such
  a session in its short-run check and keeps the best/worst line.
- **`merge.sh --finish` keeps the worktree of a running reviewer:** it removed any clean worktree whose
  branch was in master. It now removes only worktrees of branches that the series merged.
- **The merge script tests pass in the CI container too:** the scratch repository did not ignore
  `.claude/worktrees/`, so a commit of test inputs failed and two rows checked nothing. A user
  git ignore file hid this on one machine. The tests now ignore that file and stop on a failed setup commit.
- **A host stall marks the stalled tick, and an overrun tick is never a network stall:** the
  `overrun` flag meant only "this tick started late", so a host freeze inside the probes of tick
  N flagged tick N+1, and tick N (with an RTT that held the freeze) counted as a network stall.
  Now a tick whose probes run longer than 1.5 periods is `overrun` too, and the analysis does
  not count an overrun tick as a stall. Old sessions keep the old flag; no stored field changed.
- **A host freeze shorter than 1.5 periods is no network stall:** a tick with a probe RTT above
  `probe_timeout_ms` by more than a margin (the larger of 50 ms and 5 % of the timeout, for timer
  jitter) is `overrun` too (a responsive host reads every answer within the timeout).
  Before, a 1.3 s freeze at a 1 s period counted as one network stall. The alert of a stalled
  host now names both causes: ticks that started late and ticks that ran long.
- **A driver reset has the time it happened:** the `ifindex` change was found by the host poll
  (every 30 s), so the alert came up to 30 s late, missed the 5 s rule of the analysis, and the
  network was blamed. The tick now reads the `ifindex` of every interface each second. When the
  interface goes away and comes back later, the alert has the time of the first tick without it,
  not the time of its return.
- **Roam and reconnect have the time they happened:** the nl80211 listener now reads `CMD_ROAM`
  and `CMD_CONNECT` and records `roam` or `reconnect` at once. The station poll stays the
  fallback; it and the listener give one event per change (also one `channel_change` after a
  channel switch, not two).
- **A roam or channel change seen only by the station poll matches by its window:** the event
  stores `not_before`, the time of the last poll (an optional field; old sessions load and keep
  the old rule). The analysis takes the change as near an outage when the window from the last
  poll to the event touches the roam or channel window of the outage. Before, a roam 1 s before a
  4 s outage, polled 16 s later, was not near. A window longer than 120 s matches only by its
  event time. A channel change from the poll is not AP-side evidence (only one with an exact time
  is), and the new AP's channel after a roam is no channel change.
- **`operstate` "unknown" with carrier is a link that is up:** a driver that does not set
  `operstate` gave `LinkDown` for the whole session.
- **A path probes its own DNS servers when the host gives them:** without `[targets] dns_servers`,
  every path probed the global resolv.conf, also a server that only a VPN reaches. The order is now:
  configured servers, the servers of the link (systemd-networkd or systemd-resolved state files),
  the global list. Known limit: without readable per-link files, a VPN-only global server still
  gives `DnsDown` on the other paths.
- **A failed counter read gives no traffic:** the interface counters read as 0 on an error, so the
  next good read showed the whole counter as one tick of own traffic. Now that tick and the next one
  have no byte and packet deltas.
- **The own-traffic rate uses the real time between two samples:** it divided the byte and packet
  deltas by the nominal tick, so after a skipped tick the rate doubled and a normal tick could count
  as own load. Recordings without tick times, and gaps above 10 s (clock step, suspend), keep the
  nominal tick.
- **A support pack point with no measured time says "no data":** it printed "0.00% (Poor)". The
  ticket text, Markdown and HTML now print "no data" and no status. In the JSON, `hours`,
  `availability_pct`, `outages_per_h` and `micro_per_h` of such a point are `null`, and `status`
  is "no data". The pack also leaves its zeros out of the before/after check and the best/worst
  finding.
- **The Markdown anomaly list no longer cuts silently:** above 100 periods it keeps the 100 longest and ends with a line that counts the rest.
- **The support pack masks a bearer credential on the next line and after a spaced `=`:**
  `bearer:` with the value on the next line kept the value, and `bearer = x` masked the `=` and
  kept `x`. A separator glued to the value (`bearer ="x"`) now reads as after `password`. The
  word after `Basic` or `Bearer` is now masked on a later line too, unless it ends with `:` (a new
  header, `Host:`) or holds a secret key and its separator (`password=x`).
- **The support pack and the web report give the same headline:** the pack had five headlines
  of its own. A weak but clean Wi-Fi (signal -70 to -75 dBm, or many retries, with no Wi-Fi
  incident) next to a healthy cable got "drops occur indoors over Wi-Fi" while the web said
  "clean". Now `verdict::headline` makes every headline. Other network, a changed DHCP server and
  router resets are headline codes there (`other_network`, `dhcp_server_changed`,
  `router_resets`), so the web also shows the last two, with a title and tone of their own. A
  changed default gateway IP alone does not set the DHCP headline. A Wi-Fi fault needs a
  network-caused incident of a Wi-Fi path: a Wi-Fi incident, or a Wi-Fi-only session that failed
  while a concurrent cable session stayed up; it gets the Wi-Fi headline. Drops only during our
  own speed test get the web sentence for them; one path with such drops says so
  (`single_load`). Weak signal uses the one limit of -75 dBm.
- **The session list counts availability as the report does:** `availability_pct` of
  `summary.json` counted the debounced verdict, so drops of 1 or 2 s were lost: the list could
  say 100 % where the report said 99.80 %. The monitor now counts every bad tick of each path,
  and with more than one path it writes the lowest availability. The field name stays. Sessions
  recorded before keep their stored number. The two numbers can still differ for a session with
  incidents of the measuring host (the report leaves them out) or with a restart (the stored
  number covers the last run only).
- **A reopened session cannot damage a day file that is still compressed:** `close` stops
  waiting after 10 s, but the compression can go on. A new open of the session then wrote the
  same temporary file, and the day could end as an empty `.jsonl.gz` with the `.jsonl`
  removed. A compression now locks its `.jsonl` until it ends. A later one leaves that file
  alone, and the open does not remove its temporary file.
- **A stop does not wait for queued compressions:** `close` waited up to 60 s for all of them,
  but the service has a 20 s stop timeout, so `systemd` could kill it, and a session switch
  waited too. `close` now cancels the waiting compressions at once and waits at most 10 s for
  the one that runs (this replaces the 60 s wait of the one-at-a-time entry). The next open of
  the session compresses the files that stay `.jsonl`.
- **The support pack masks every `Authorization` value:** a value with no scheme
  (`Authorization: x`) or with another scheme (`Authorization: Token x`) stayed in the text. All
  of the value of `Authorization` and `Proxy-Authorization` is now masked: a quoted value to its
  quote, other values to the end of the line (in a query, to `&`). The credential after `Basic`,
  `Bearer` or `Digest` is now also masked after other secret keys (`token=Bearer x`,
  `proxy_auth: Basic x`). `Basic` or `Bearer` at the end of a line no longer masks a header name
  (`Host:`) on the next line.
- **The provider pack keeps confirmed incidents in a long log:** the incident table kept the 50
  longest episodes before the ticket text put network-caused ones first. With 50 long unattributed
  outages, two short network outages were in no format. For the `isp` audience, network-caused
  episodes are now kept before unattributed ones, and the note of a cut Markdown or HTML table
  says so. Other audiences keep the 50 longest.
- **Old day files are compressed one at a time:** a resumed long session started one gzip per
  old file at once, and midnight one per stream. On a small host this made overrun ticks and
  observer incidents. One compression runs now and the others wait. `close` waits for them for
  60 s as before; files that still wait then stay `.jsonl` until the session is opened again.
- **The packaged config now compresses old session files:** `/etc/linkwatch/linkwatch.toml`
  of the `.deb` package set `[storage] compress_old = false`, while the code default and the
  documents say that old daily files become `.jsonl.gz`. The packaged value is now `true`. An
  upgrade keeps a config file that you changed; set `compress_old = true` there yourself.
- **The documents match the product:** UI tab names, CLI commands and options, the web API
  (`/api/support-report`, `{id}` routes, the token and host rules), the redaction of MAC
  addresses, and what is built and what is not in the architecture, roadmap, host isolation and
  UI design documents.
- **The "ISP hop unknown" limit no longer says "never found":** since it fires per outage, the
  hop may have answered at other times. The text of `sb_isp_hop_unknown` now counts the outages
  beyond the router without a known hop (new argument `n`; EN and UK, web and support pack).
- **The "ISP hop unknown" limit counts only outages beyond the router, once per incident:** a
  Wi-Fi path alone beyond the router with a good cable is a Wi-Fi problem, yet the limit counted
  it; now a `wan_down` state counts only for a one-path verdict. Two outages that one incident
  joins (through an episode of another path) were "2 outage(s)"; the limit now counts the
  incidents of the incident count, so it never names more outages than there are incidents.
- **The one-path headline names the longest network outage:** the longest outage came from every
  episode but the observer ones, so one 900 s inconclusive episode next to one 3 s network outage
  gave "longest outage 900 s". It now comes from network-caused episodes only (ADR 0002). The
  availability stays the figure of the path (`f_iface`); the sentence names it "all causes but
  the measuring host" and gives the inconclusive count (new argument `inconclusive`).
- **The one-path headline gives the advice by role:** a Wi-Fi interface that never joined a
  network got "connect the cable". Now only an Ethernet interface gets the cable advice; a Wi-Fi
  interface gets the new code `single_health_no_wifi` ("connect it to the Wi-Fi", EN and UK, web
  and support pack). An interface of another role gets "add a second path".
- **A Wi-Fi interface that never associated is a path that never had link, in reports too:**
  offline, a Wi-Fi interface without carrier on every tick counted as one session-long Wi-Fi
  outage (0 % availability), joined every outage of the other path into one incident and hid
  `f_never_link` and `single_health_no_wifi`. As in the live view, a Wi-Fi interface takes no
  part until it has link in the run; after that, losing association is a Wi-Fi outage. The
  first seconds of a run before the Wi-Fi associates are no longer an outage either.
- **The one-path advice looks at the role of the measured path:** a measured `eth0` with an
  unlinked `eth1` got "connect the cable to separate Wi-Fi from the line", and a measured Wi-Fi
  with a second unlinked Wi-Fi got "connect it to the Wi-Fi". A second path of the same role does
  not separate Wi-Fi from the line: the advice now names an unlinked path of the other role, else
  it says to add a second path.
- **The one-path health sentence says what its availability counts:** "all causes but the
  measuring host, 0 inconclusive incidents" now reads "counting downtime of every cause except
  the measuring host", and names the incidents that could not be attributed to a cause only when
  there are some. The Ukrainian text uses the same term as the other inconclusive sentences (web
  and support pack).
- **Support pack masks credentials after a spaced `Authorization` separator:** with
  `Authorization= Basic x`, `Authorization =Basic x`, `Authorization :Bearer x` or
  `Authorization : Digest ...` the credential stayed in the pack, and after
  `Authorization = Basic x` only the word `Basic` was masked. All three schemes are now masked
  with every spacing of `=` and `:`, with and without quotes.
- **Support pack masks the same spellings of `Proxy-Authorization`:** the credential stayed
  after `Proxy-Authorization= Basic x`, `Proxy-Authorization : Basic x` and similar forms.
- **Support pack masks credentials after a quoted `"Authorization"` key:** a line such as
  `"Authorization"=Basic x` kept the credential.
- **A `Digest` value no longer masks a word of the next line:** this happened after
  `Proxy-Authorization:` and after `Authorization =`.
- **The "ISP hop unknown" limit sees every outage without a known hop:** the limit
  `sb_isp_hop_unknown` was off for the whole session when the ISP hop answered once, in any
  run. An outage beyond the router after a hop change, or in a later run where the hop never
  answered, then had "0 line/ISP" with no warning. The limit now looks at each network-caused
  outage beyond the router and fires when the hop was not known for it.
- **`analyze` gives the headline:** the CLI printed findings first, with no headline sentence,
  while the web report and the support pack had one. The Markdown report (CLI and web export)
  now shows the headline of `verdict::headline` after the period. The JSON report (`analyze
  --json` and web export) has the new fields `verdict`, `verdict_summary`, `verdict_code` and
  `verdict_args`, with the names of `GET /api/report`. These reports use no live verdict.
- **A long running session needs less memory when the web opens it:** the first read kept every
  event in memory, with one heartbeat per 10 s by default, until it read the samples. It now
  keeps only the notes of a new ISP hop. The pass over the lines that the web line cap leaves
  out also reads only those notes.
- **The support pack shows the limits of the session:** the web report and the Markdown report
  said that the ISP hop was never found, but a letter built from the pack did not, so "0 line/ISP"
  could read as "the line was fine". Text, Markdown and HTML now list every session limit (EN and
  UK), and the JSON has a new field `session_limits`.
- **The Ukrainian support pack is Ukrainian:** findings, session limits, incident details, table
  headers, the note and timestamp labels, units and state and cause names were English. The
  message code now selects the text of the web UI catalog (`locale_uk.ts`). The JSON keeps the
  codes in `state` and `cause`. The English pack changes only by the new limits section.
- **The support pack says when its incident list is cut:** the table kept the newest 50 rows
  and no format said that rows were missing, so old outages could leave the pack behind newer
  micro-drops. A longer log now keeps the 50 longest episodes (equal duration: the newest),
  listed newest first. The ticket text lists the 5 longest. Text, Markdown and HTML say how
  many of how many incidents they show (EN and UK), and the JSON has a new field
  `incidents_total`. The router and DNS asks now take their times from all episodes.
- **The provider ticket text shows confirmed times first:** it listed the 5 longest incidents, and
  inconclusive episodes are often long, so a provider could read only "not attributed" rows. For
  the `isp` audience it now lists network-caused incidents first, then the longest, and its note
  says so (EN and UK). Markdown, HTML and the other audiences do not change.
- **The router and DNS asks share the time list of the ISP ask:** one pass over all unprovoked
  episodes now builds the times of the three asks, so a router or DNS episode that is not a table
  row (the newest or the oldest of a long log) is still quoted. No output change.
- **The web report of a line-capped session keeps hop notes and reads old days faster:** when
  only the event data was over the limit, a note of a new ISP hop was lost, and the web report
  could blame the line where `linkwatch analyze` said `upstream_problem`. The pass over the
  samples left out could also stop early, at a line with the same `seq` and `run` as the first
  line kept; it now ends at the day and the line count of the cut. For the days before the cut
  it reads only a few fields of each line, not the whole record.
- **The headline of a one-path session gives its health:** it said only "Single monitored path
  had N incident(s)", which read as a warning for a path up 99.99 % of the time. It now gives
  the availability and the longest outage of the measured path first. When a configured path
  never had link, it says to connect that cable instead of "add a second path" (codes
  `single_health`, `single_health_no_link`).
- **The report says when the ISP hop was never found:** "0 line/ISP" in the incident count read
  as "the line was fine", but without one answer of the hop no tick can name the line. A
  session blind `sb_isp_hop_unknown` (element `line`, M16) now says that the line and the
  internet beyond it are not separated, when a network incident failed beyond the router.
- **The live web report gives the same verdict as a full load after an ISP hop change:** a live
  session read all new events before all new samples, and its first refresh reads the whole
  session, so the note `isp hop X (was Y)` came before every sample of its run. An outage after
  a new hop that never answered was `internet_problem` live (`line_problem` with
  `--reclassify`) and `upstream_problem` in `linkwatch analyze`. Each refresh now merges its
  new events into its new samples by the same ordering rule as the full load.
- **A drop just after the monitor's own Wi-Fi scan is no longer blamed on the network:** the
  radio comes back from the off-channel scan 1-3 s late, but only the `scan_active` ticks were
  marked. A drop that started 1-3 s after the last scan tick was a network incident and fed the
  micro-drop count, the availability and the headline. A tick up to 3 s
  (`classify::limits::SCAN_TAIL_HOLD_S`) after the last scan tick now counts as part of the scan:
  the live classifier opens no outage on it, and the analysis marks its drop observer-caused.
  The live loop and `--reclassify` use the same rule (`classify::ScanTail`).
- **The scan tail now applies to every own-activity check:** a DNS query lost in the tail no
  longer counts towards `dns_down` (live, analysis and `--reclassify`), and a slow tick in the
  tail is no longer a network stall. The analysis starts a new tail for each run, as the live
  classifier does. Bad ticks in the tail no longer also get the 2 s scan allowance: a real 5 s
  drop that starts just after a scan is no longer `observer_confirmed`.
- **The web report of a line-capped session keeps the ISP hop state:** the lines the cap
  drops now seed the hop rule, so the web report gives the same verdict as the CLI. A clock
  step back in a run no longer changes verdicts or slows `--reclassify`.
- **`--reclassify` and the analysis give the live answer when discovery changes the ISP hop
  in an outage:** the loader read the events after all samples, so `--reclassify` saw the note
  `isp hop X (was Y)` too late: an outage that began while the old hop was known stayed
  `isp_down` and `line_problem` to its end, while the live loop said `wan_down` and
  `upstream_problem` after the note. The loader now merges samples and events by time. The
  analysis also decided the hop rule once, at the episode start; it now decides it per bad
  tick, as the live loop does. An outage that begins before a new hop answers and goes on after
  it answered is `isp_down` and `line_problem` again, not `wan_down`.
- **Support pack lists the access-line times when the line episode is old:** the ISP ask took its
  times from the newest 50 rows of the incident table. A `line_problem` episode older than those
  rows made the ask say "inspect access line at listed UTC timestamps" with no time listed, and
  the rationale said "the listed times are only the 1 outage(s)" over an empty list. The times
  now come from all unprovoked episodes, and the ask names the line only when a line time exists.
- **A real outage after a host stall alerts as an outage:** the host-stall mark stayed on a
  verdict that began on a late tick, also when the host had recovered and the outage went on over
  many ticks on time, so a confirmed outage was sent as "measuring host stalled" (not urgent).
  The mark now clears after 5 ticks on time in a row (never fewer than the debounce), and the
  outage time of the alert starts again at that moment: a stall of 59 s plus one tick on time no
  longer sends the urgent outage alert. A host-stall alert has its own key and does not hold
  back the urgent alert of an outage that goes on after the host is on time.
- **The analysis forgets the ISP hop when discovery changes its address, as the live loop
  does:** the live loop forgets the hop when discovery finds a new hop address; the analysis
  and `--reclassify` kept the old hop known for the rest of the run. An outage before the new
  hop answered was `upstream_problem` live and `internet_problem` (or `line_problem`) in the
  report. The analysis now reads the `isp hop X (was Y)` note that the live loop already
  writes; no file format changed. The hop is also looked up by run, not by time, so after a
  backward clock step one run no longer lends its hop answer to another.
- **The ISP hop is known per run in every analysis:** the analysis without `--reclassify` kept
  one first hop answer for the whole session, so an outage in a later run where the hop never
  answered was `internet_problem` (or `line_problem` for an old recorded `isp_down`), while the
  live loop and `--reclassify` said `upstream_problem`. The live loop keeps the hop memory when a
  restarted tick loop continues the run, and forgets it when discovery finds a new hop address.
- **Support pack masks `Authorization: Basic` and `Digest` credentials:** the token after
  `Basic` or `Digest` (any case, also `Proxy-Authorization`) is masked like the one after
  `Bearer`. The plain word `basic` in a sentence stays.
- **Support pack masks glued and `Digest` credentials in full:** `Authorization:Basic x` and
  `Authorization=Basic x` (no space) masked only the word `Basic`, so the credential stayed. After
  `Digest` only one token was masked, so `response`, `nonce` and `cnonce` stayed (an offline guess
  of the password). The credential, and the rest of a `Digest` header line, is now masked.
- **A configured ISP hop that never answers no longer names the line:** the live loop counted a
  hop set in the config (or found once) as known from the first tick, so every failure beyond the
  router was `isp_down` and the live verdict, the alert, the advisor and the live hero said
  `line_problem`. The hop now counts as known only after it answered echo in this run. The
  analysis without `--reclassify` treats a recorded `isp_down` episode that started before the
  hop first answered as `wan_down` (cause `upstream_problem`), so the web report, the Markdown,
  the support pack row and its ISP ask agree with `--reclassify`. `--reclassify` forgets the hop
  at the start of a new run, as the live loop does (ADR 0009).
- **The support pack ISP ask names the access line only when the hop was seen down:** a pack
  with only `upstream_problem` incidents asked the ISP to inspect the access line and CMTS/ONT
  signal. It now asks to inspect the path beyond the router (line or ISP network). When it names
  the access line, it quotes only the times with the hop seen down, not the newer
  `upstream_problem` times, and the rationale says so. `internet_problem` incidents (the hop
  answered) no longer trigger the ask. The rationale says "every monitored path", not "wired
  Ethernet and Wi-Fi" (two Wi-Fi paths also give the verdict). English and Ukrainian.
- **The headline names a located fault beyond the router:** three `upstream_problem` episodes
  (ISP hop not yet known) outvoted two `line_problem` episodes, and the headline said the hop was
  not seen in a session that saw it down. When `upstream_problem` wins the vote and located
  episodes (`line_problem`, `internet_problem`) are at least 1/3 of the episodes beyond the
  router, the headline names the located layer. `upstream_problem` episodes still vote against
  the router and Wi-Fi layers, and one short located episode does not outvote many unlocated
  ones (ADR 0009 addendum).
- **An alert after a long host stall no longer blames the network:** when every tick ran late
  for longer than the overrun hold, the verdict of those ticks went out as an urgent outage alert.
  It now says that the measuring host stalled and the fault is not confirmed as a network fault
  (not urgent). A verdict that starts on time ticks alerts as before.
- **A minute re-opened after a clock step back keeps its weight:** its old median came back as
  one value, so one new RTT moved the minute as much as all old ones. The old median now counts
  once for each value it was made of.
- **Support pack session time across midnight:** the local time of an incident now shows the
  date when it is not the UTC date. The bufferbloat ask quotes its times as `UTC / session time`,
  like the other asks (it showed UTC only).
- **Strict redaction of the host name is linear:** a host name inside a word made the search
  scan the text before it again for every character (quadratic on long notes).
- **Support pack masks a secret written as `key =value` or `key :value`:** `password =hunter2`,
  `psk :hunter2`, `"password" :"hunter2"` and `x-api-key =zzz` kept the value, because the
  separator was glued to the value and not to the key. The value is now masked (a strong key
  word, or a compound or quoted weak one). `the key =5` stays plain text.
- **Reports with many episodes and Wi-Fi samples finish faster:** the signal and busy-channel
  notes sorted all Wi-Fi samples of the interface once per episode. The usual levels are now
  computed once per interface. The notes do not change.
- **An unseen ISP hop no longer names the line:** when every path reached the router and failed
  beyond it, and the ISP hop never answered (or was not found), the verdict was `line_problem`
  without proof. It is now the new verdict `upstream_problem`: beyond the router, line or internet
  unknown (ADR 0009). The headline, the Markdown and web reports, the support pack (it still asks
  the ISP and quotes the times), the advisor, the alerts and the incident totals show it.
- **A long session loads faster:** the counting pass of the line cap parsed every line as a full
  record, and the reader then parsed it again. The counting pass now reads only the `seq` of each
  line (the same filter: bad and blank lines and copies of a `.gz` day do not count).
- **A clock step back keeps the span without link whole:** the end of a span without link
  (a cable that lost carrier) was set to the time of the last sample, so a sample with an earlier
  time cut the span short. The Wi-Fi episode next to it then lost its witness, and a router
  problem showed as a single-path problem. The end now never goes back.
- **History reads keep their disk permit until the read ends:** the permit that limits parallel
  history reads (`MAX_DISK_READS`) stayed in the request handler. A client that disconnected freed
  it while the blocking read went on, so more reads than the limit could run together. The permit
  now moves into the blocking task.
- **Strict support pack masks a whole SSID after `ssid=`:** `ssid=My Home WiFi` hid only `My`.
  The name now runs up to the next ` key=` (or a comma, a bracket or the end of the line).
- **Strict support pack masks an IPv4 address at the end of a sentence:** `lost 10.1.2.77.`
  kept the address, because the full stop was read as part of it.
- **Support pack hides the user and password of a URL:** `scheme://user:pass@host` kept
  `user:pass` in Standard and Strict. The user information is now masked.
- **Support pack hides values of compound and quoted keys:** `api_key: x`, `x-api-key: x` and
  `"auth": "x"` kept the value when it came after a space. A weak word (`key`, `auth`) is now a
  secret key when it ends a compound key or is quoted as a key.
- **Support pack hides `password = x` and `"password" : "x"`:** a secret key followed by a
  separate `=` or `:` token left the value in the text. The value is now masked.
- **Episodes that start in the same second have one order:** the episode list was sorted by
  start time only, so two paths that failed in the same second were listed in the order their
  samples arrived. The order of `episodes`, of the incidents and of the `a_other_path` evidence
  could change between two analyses of the same data. One key (`Episode::time_order`: start,
  then interface name, then end) now orders the analyzer, the comparison, the web report and
  the support pack.
- **One median, without NaN:** the analyzer used a second median function that did not drop
  non-finite values, so a NaN value moved the median (a NaN sorts last). There is now one
  `classify::median`; it drops NaN and infinite values in one place.
- **One whole-session analysis at a time, also after a client leaves:** the `report_build` permit
  of the live report, the report export, the comparison and the support pack stayed in the
  request handler. A client that disconnected dropped the handler and freed the permit while the
  blocking analysis went on (it cannot be cancelled), so the next request started a second
  analyzer of a whole session at the same time. The owned permit now moves into the blocking
  task and is freed when the analysis ends.
- **An old session shows its own headline:** `GET /api/report?session=<old>` applied the verdict
  of the running monitor to the report of a session that is over, so a session with a Wi-Fi
  problem showed "all paths healthy right now". The live verdict now applies only to the
  session that is running (the CLI never applied one).
- **The line cap counts what the loader reads:** the cap counted raw lines, so malformed lines,
  blank lines and the lines of a `.jsonl` that are also in the `.gz` of its day made it
  leave out too many valid lines, and the finding named a wrong number of them. It now counts
  the lines that the reader returns (the same filter). The counting pass is skipped when the size
  of the files shows that they cannot reach the limit (a session that fits is read once, not twice).
- **A long session shows its newest data in the minute history and the event list:**
  `GET /api/minutes?session=` and `GET /api/sessions/{id}/events` read the first
  `MAX_SCAN_LINES` (3 million) lines of a stream, that is the oldest ones, and ignored the rest.
  They now read the newest lines through the same cap as the report (`session::Capped`), and
  say how many older lines were left out in a new field `cut_lines` of the response (0 when
  nothing was cut). `minutes_from_disk` is split into one function per stream.
- **Support pack shows incident times in the session's offset:** the "local time" of the
  incident table and the evidence times of the asks used the time zone of the host that builds
  the pack (`chrono::Local`). They now use the UTC offset of the session (`Report::tz`), so the
  same session gives the same pack on every host. The table code moved to `incident_rows.rs`
  (`support_report/mod.rs` is 44 lines shorter).
- **Support pack redaction gaps closed:** a MAC address now keeps the vendor half (first three
  octets) and loses the device half (it kept the device half before), also without separators
  (`aabbccddeeff`) and in the Cisco form (`aabb.ccdd.eeff`). The strict level masks every IPv6
  address and prefix (`2001:db8::/56`) as it masks IPv4. SSIDs are masked after `"ssid":`,
  `ssid=` and after `SSID` without quotes (to the end of the line, a comma or a bracket). Query
  secrets (`?a=1&token=x`), `Bearer ...`, `password=...`, `file:` URLs, `/root/`, `/srv/` and
  `~/` paths are removed, also after a tab or a new line. One tokenizer reads the whole text
  (it split on spaces only).
- Analysis no longer depends on the time zone of the host that runs it: hour rows, evening
  hours, hour patterns, note times, Markdown/compare times and router log times use the
  session's UTC offset (`tz_offset_s`; UTC when missing).
- An episode that no stage attributed is never counted as network-caused (default attribution
  is now `inconclusive`); mismatched internal stage lengths stop instead of being truncated.
- A busy channel or weak signal now also blinds a "host and network" finding: a host fault can
  no longer make a Wi-Fi-only drop count as a network incident.
- An all-paths outage before the ISP hop first answered is a line problem in the report, as in
  the live view and `--reclassify` (was an internet problem).
- Another path counts as a witness only when it was present during the episode (a cable added
  days later no longer turns a single-path drop into a Wi-Fi problem).
- Lower memory for long sessions: closed minutes keep only their RTT medians.
- **No blocking lock in the report handler; the export is built like the report; the live
  analyzer is not kept for nobody:** `GET /api/report` locked a `std::sync::Mutex` inside the
  async handler while a blocking task held it for the whole read of a long session, so one
  request could hold an async thread for seconds. The lock is now taken only on the blocking
  thread (`analyze_report` also drops the analyzer of a session that is not running any more).
  `GET /api/report/export` read the whole session on every request, with no permit and no
  cache; it now takes the `report_build` permit and its result is reused for 60 s, like the
  report (two exports are kept, one per format). The running session's analyzer is dropped after
  10 minutes without a request (`RUNNING_IDLE_MAX`); the next request reads the session again.
- **Support pack and comparison take turns:** `GET /api/support-report` and `GET /api/compare`
  (no token needed by default) each read up to 8 whole sessions, and parallel requests did that
  at the same time, so their analyzers added up in memory. They now take the same one permit as
  the live report (`report_build`), wait up to 60 s for it and then answer 503. The sessions are
  loaded one after the other by one function, and only their results stay in memory.
  `support_report` is split into request checks, loading and formatting (it was 90 lines).
- **Lines written to an earlier day are no longer lost in the live report:** the live reader
  never looked at a day older than the one it was reading. A host with no real-time clock
  (Raspberry Pi without RTC) restarts with its clock on the day before and appends to the
  files of that day, so those lines never reached the live report, and the order of lines was
  no longer the one of a full load. The reader now remembers the sizes of the files of every
  day it left. A change (new lines, or a new `.jsonl` next to the `.gz` of that day) starts a
  full re-read, as a shrunk file does. Gzip of a left day is not a change. The cursors are an
  array of `Stream::ALL.len()` (was a fixed 5).
- **The web report no longer freezes at the line limit:** the live report read at most 3,000,000
  lines per stream and kept the oldest ones. A session with 2 interfaces reaches that on day
  about 17, and from then on the report stopped changing, with no sign of it. The running
  session (`LiveSession`) reads only new lines, so it has no limit now. A full load with a
  limit (finished sessions, compare, support pack) keeps the newest lines and leaves out the
  oldest. The report says so: a finding `f_lines_cut` ("... the oldest N lines were left out.
  This report starts at ...") and an entry in `monitor_gaps`. No golden fixture changes (no
  fixture is near the limit).
- **Live verdict guards:** a tick that started late (host stall: `overrun`) has probes that timed
  out because the measuring host was slow. Its verdict is no longer used: the monitor keeps the
  verdict it held, so the live status, the verdict-change events and the alerts do not report a
  network fault that the observer made. A live verdict `Unknown` (the monitor has classified
  nothing yet) no longer hides the report: the headline of the report is used, as without a live
  verdict. `tick_loop` is 32 lines shorter (alerts moved to `alert_on_verdict`).
- **One headline rule on the web:** the cached web report put the live verdict on its headline
  with `verdict::explain`, which knew nothing about incidents that could not be attributed or
  about a long degraded path. A report with 2 such incidents said "all healthy" as soon as the
  live verdict was `all_ok`, but a fresh build said "2 incident(s) could not be attributed".
  The cache now keeps `verdict::Basis` and asks it for the headline of each request, so both
  paths give the same sentence. `verdict::explain` and the second Wi-Fi signal lookup are gone,
  and the live verdict is set as a typed field, not by patching JSON. `GET /api/report` has a
  new field `inconclusive_incidents`; the report tab shows it as a card "Not attributed". No
  golden fixture changes.
- **Onset state follows the noise rule:** `onset_state` was the first bad state, even when it
  was a one-tick blip that `dominant_state` rejects. It is now the first state (in order of
  first appearance) that has at least a quarter of the bad ticks or is the most frequent one,
  the same share rule as `state`. One `LanDown` tick and then 80 `WanDown` ticks now give onset
  `WanDown` (no "started as" badge); 40 `LanDown` then 41 `WanDown` still give `LanDown`. No
  golden fixture changes.
- **Router reboot that drops both links:** a wired path that lost carrier is no longer ignored
  at once offline. A Wi-Fi episode with a cable that lost link within the last 15 s now gives
  `router_problem`, as the live loop does (before: `single_path`, because the cable counted as
  "no link, not comparable"). The window is one constant, `classify::limits::
  WIRED_LINK_LOSS_WINDOW_S`, and one function, `classify::takes_part_in_verdict`; the live loop
  and the analyzer both use them. Such a cable is listed as a failing other path for the
  attribution. A cable that was unplugged longer than the window before the episode still gives
  `single_path`. New golden fixture `synthetic-router-reboot`. No existing fixture changes.
- **Cross-path cause sees the paths that are still fine:** `cross_path` passed only the failing
  paths to `classify::verdict`, so the branches "a path is still fine" never ran with 3 or more
  paths. Two Wi-Fi adapters with `LanDown` next to a good cable gave `router_problem`; the live
  loop gives `wifi_problem`. Every comparable path now goes in, with its state (fine paths as
  `Ok`), one entry per path. Results for 2 paths do not change. New golden fixture
  `synthetic-three-paths` (made by `scripts/make-synthetic-fixtures.py`).
- **One "ISP hop known" rule:** the offline analyzer marked the ISP hop as known when any
  sample had an `isp` field. The live classifier and `--reclassify` mark it known only after
  the hop answered at least once. The analyzer now uses the same rule. A session whose ISP hop
  never answers (DOCSIS first hop) now gives `line_problem` for a joint internet outage, not
  `internet_problem`. Golden: `synthetic-dual-path` (reclassified view) changes from
  `internet_problem` to `line_problem` for the joint outage, because its hop answers 0 of 40
  times.
- **Live session: a half-done gzip no longer forces a full re-read.** The writer puts the
  `.gz` in place and removes the `.jsonl` after that. A refresh between the two steps saw a
  write to the day and loaded the whole session again. It is now seen as gzip.
- **The live verdict is held over late ticks for at most 5 in a row.** On an overloaded host
  every tick is late, and a real outage stayed `all_ok` with no alert. After 5 late ticks the
  verdict of the tick is used (`classify::limits::MAX_HELD_OVERRUN_TICKS`).
- **Per-minute RTT after a clock step back.** Samples of an earlier minute were dropped until
  the clock passed the old minute. They are now merged into that minute. A minute that was
  closed before gets an estimated median (the raw RTTs are gone). In-order data is unchanged.
- **Cross-path stage: faster span lookup.** Coverage and no-link spans are found by binary
  search, not by a scan of all spans per episode. No change in results.
- **Markdown report header names the time zone** (`times in UTC+02:00`, or `UTC`) and no
  longer says "local time" for a session without an offset.
- **An old DHCP server change no longer replaces the live headline of an outage.** In the live
  view a failing layer that the monitor sees now (every layer verdict; not `single_path`, which
  names no layer) keeps its own sentence when the last DHCP server change came more than 600 s
  before the live verdict began (`verdict::limits::DHCP_CHANGE_OLD_S`). A recent change, or one
  whose time is not known, keeps the DHCP headline. The DHCP change stays in the findings and the
  security events. A finished report keeps the DHCP headline over a line outage (task 0291).

- **rtnetlink events (task 0437, items 6 and 7):** an rtnetlink listener that cannot open (the
  first snapshot can time out at a busy start) is opened again every 60 s, and writes `not_seen`
  once; a stop request ends the wait within 1 s. After a `gap` (lost kernel messages) the listener
  compares the new snapshot with the state before and writes each difference, so a link that went
  down in the lost messages and stays down has a `link_down` after the `gap`. A link that went down
  and up again in the loss gives no record.
- **Run counters (task 0437, item 8):** `not_seen` lists `speed_mbps` and `duplex` of an interface
  only when the file does not exist. Wi-Fi, or a cable port without carrier, has the file but no
  value, and is no longer listed every 10 s.

### Changed
- **Web UI modules (task 0345):** `timeline.ts`, `site.ts` and `wifi.ts` are split by concept
  into smaller modules (chart helpers, timeline overlay, session and LAN timelines, site
  geometry, live RF, plan SVG parts, plan zoom, topology, spectrum, masked MAC), each under
  500 lines. The server serves the new modules. No UI or behaviour change.
- **The support dialog says what Standard redaction does not hide:** a note next to the
  download buttons (English and Ukrainian) tells that Standard hides paths, secrets and the
  device half of MAC addresses, and that only Strict also hides IP addresses, Wi-Fi names
  (SSID) and the host name.
- **The web report of a running session reads only new lines (R9).** `GET /api/report` and its
  export keep the analyzer of the running session and take the lines that the monitor wrote
  since the last request (`session::LiveSession`). Before, every rebuild re-read and parsed the
  whole session (about 6 s for 7 days on a fast core). Now a rebuild takes about 0.3 s. The
  report is reused for 1 min (was 5 min). Other sessions are read whole and cached as before.
  Reports are the same; no golden snapshot changes.
- **Less memory per session (R9).** Each probe RTT is kept once (was up to three times) and
  events that no stage reads (state changes, verdict changes, notes) are not kept. A 7-day,
  2-interface, 1 s session needs about 15 % less peak memory to load (73-76 MB to 63-65 MB in
  the perf test, docs/ROADMAP.md section 9).
- **Markdown reports use the JSON names:** the outage table of `linkwatch analyze` and the
  compare report no longer print Rust `Debug` names. They print the serde names, as the JSON
  report does: `lan_down (started as wan_down)` instead of `LanDown (started as WanDown)`,
  `wifi_problem` instead of `WifiProblem`, `network` instead of `Network`, `shared_outage`
  instead of `SharedOutage`. This changes Markdown output only. The golden snapshots (JSON) do
  not change.
- **One rule "counts as network-caused":** `Episode::is_network_caused` (attribution `network`,
  `network_despite_host` or host plus network; origin not `observer`; not load-provoked) now
  decides the headline layer, `network_incidents`, `incidents`, the `f_incidents` finding, the
  cross-session clusters of `compare` and the support pack. Before, each surface had its own
  rule. The cause of an incident now comes from its longest network-caused episode; an
  observer, load-provoked or inconclusive episode never names it. `causes` counts the same
  episodes.
- **Inconclusive incidents:** new count `inconclusive_incidents` in the report. An incident that
  has only inconclusive episodes is no longer a network incident of some layer. The new finding
  `f_inconclusive_incidents` shows the count. The support pack lists such outages with the
  mark "not attributed" (field `inconclusive` of an incident row) and never puts them in the
  ISP, router or DNS timestamps or in an ISP ask.
- **Headline codes:** new `inconclusive` ("N incident(s) could not be attributed — see the
  limits listed in the report."), used when the only non-OK incidents are inconclusive. New
  `degraded` ("No outages, but <iface> had loss or delay for X% of the time."), used when the
  `f_degraded` finding fired and there are no network incidents. Both come before the "healthy"
  and "single path" sentences. New `all_ok_recorded`: a report without a live verdict no longer
  says "healthy right now" (`all_ok_earlier` keeps that text for a live verdict). A report that
  had only observer or inconclusive incidents no longer says "N earlier incident(s)". English and
  Ukrainian texts are in the web UI.
- **Support pack headline:** the pack no longer has its own count-based headline engine. It
  calls `verdict::headline` over all sessions, with the same counts as the web report.
  An observer or inconclusive outage is no longer worded as a "line fault". The Ukrainian
  texts follow the web UI. When router telemetry shows resets and the headline would say
  "clean", the pack says so instead.
- **`Attribution::Mixed` is now `HostAndNetwork`** (JSON `host_and_network`, UI label "Host and
  network"), so it no longer clashes with the layer verdict `Verdict::Mixed` (`mixed`, "Mixed
  problem"). The old JSON name `mixed` is still read (`serde` alias). Reports, snapshots and the
  web API now write `host_and_network`. The Markdown attribution cell shows
  `host_and_network (host N s)`.
- **A restart gap counts from the last line (task 0331):** the gap of a restart (`start.gap_s`,
  "monitor was not running for N s", blind `monitor_gap`) counts from the later of the last
  heartbeat and the last line of the run before. A heartbeat comes only every `heartbeat_s`, so
  the gap was up to 10 s too long. The store writes the new value; the readers cut the stored
  value of older sessions the same way.
- **An outage cut at its start by a monitor gap is marked (task 0332, ADR 0011):** an episode
  that starts at the first tick of its path after a restart gap above 5 s or a host suspend gets
  the blind `timing` by `monitor_gap` ("The monitor did not run for N s before this outage: its
  real start and its first state are not known.") and at most `medium` confidence. It is not
  joined with the episode before the gap, so it still counts as an incident.
- **A driver reset without an exact time keeps its observer blame at a slow tick (task 0335):**
  for an `index_change`, `other` or old alert without a cause, the window after the start is now
  max(5 s, 1.5 ticks). At a 5 s tick (Light profile) the next tick stamps a reset at the start at
  +5 s plus the wake jitter; the fixed 5 s window gave false network blame there.
- **The live verdict does not show a host stall after the late ticks end (task 0333):** the
  debounced path states keep the bad states of late ticks, so after a held stall of
  `debounce_ticks` or more late ticks the live status and a verdict-change event showed a network
  fault for up to `debounce_ticks - 1` ticks on time. Now a held late tick starts a settle window:
  the live verdict stays held until `2 * (debounce_ticks - 1)` ticks on time came in a row since
  the last late tick. A recovery (`all_ok`) shows at once. A real outage on time shows on the
  `2 * debounce_ticks - 1`-th tick on time in a row (3 → 5 ticks for the default profile; no
  change for the light profile). When the window and the late ticks together hold
  `5 + 2 * (debounce_ticks - 1)` ticks (late and on-time ticks in turn), the verdict shows with
  the host-stall mark: the alert names the host, not urgent. The stall mark now clears after at
  least `2 * debounce_ticks - 1` ticks on time. The path cards of the web UI show the debounced
  states, so for those ticks they can disagree with the held verdict. The report is not affected.
- **The live DHCP headline measures the change age from the outage start (task 0336):** the
  age of the last DHCP server change is counted to the start of the outage that is open at the
  end of the report, not to the monitor's `verdict_since`. The analyzer finds that start: a
  path's outage ends only at a tick with link that is not bad, so a restart (of any gap), a
  graceful stop or a host freeze in the outage does not move it, for every attribution. A change
  of the verdict kind (for example line to mixed) or such a hole during the outage no longer
  makes a recent change look old, so the DHCP headline stays (it was the layer sentence: false
  network blame).
  No open episode: the age is not known and the DHCP headline stays. The web report no longer
  reads `verdict_since` for the headline; `/api/status` still shows it. The report JSON has a
  new field `last_dhcp_server_change` (the time of the last DHCP server change; left out when
  there is none). The analyzer sets it from the security event, so the headline and the support
  pack no longer read the time back from the text of the event line.
- Weak Wi-Fi signal and high retry rate: one limit and one comparison each (tasks 0293, 0131).
  At exactly -75 dBm the headline now says "weak Wi-Fi signal" and the support pack counts a
  Wi-Fi symptom (the point is "poor"), as the attribution already did. At exactly 60 retries per
  minute the analysis now gives the "high Wi-Fi retries" finding, as the support pack already
  did. The limits and their predicates are in `lw_core::limits`. The advisor (`wifi_weak`) and
  the web UI (signal card tone, tips) use the same boundary: -75 dBm is weak.
- Web event timeline: the restart gap of a `start` is the gap that the report uses (from the
  last sample or event line of the run before), not the stored `gap_s`. Old sessions stored the
  time since the last heartbeat, so the timeline showed a longer gap than the report (task 0337).
- An episode is cut at its start by a monitor gap also when its path has a one-tick coverage
  span at exactly the gap begin: that tick is the last one before the gap (task 0337).
- Late ticks of a stalled host (task 0340): they no longer enter the loss window (`degraded`),
  count as a DNS failure or count as gateway evidence of a path, live and offline, and they do
  not name the state of an episode. A recovery counts `ok` and `degraded` ticks together.

### Internal
- **No function over 80 lines and no file over 500 lines in core, services and surfaces (task 0341):**
  `check`, `to_markdown`, `compare`, `build_pack`, `run_session`, `lan_loop`, `tick_loop` and four
  long tests are split; eight files lose their inline tests or move types to submodules. The live
  hold takes `LiveVerdict` directly, the restart gap has one `written_before` predicate, and
  `RUN_START_SLACK_S` is in `analyze::limits`. No output, format or API change.
- **serde_json 1.0.154 -> 1.0.157 (Cargo.lock only):** clears RUSTSEC-2026-0649 (`RawValue` from
  a `Map`) and RUSTSEC-2026-0650 (stack overflow when a `Value` is parsed), so `cargo deny` passes.
- **`merge.sh` stops three more kinds of branch before the merge (task 0277):** a branch that
  changes no file (empty commits, or commits that cancel out); a branch that raises a ratchet
  baseline (a number grows or a new key appears in a `*baseline*` or `*budget*` file); and a
  branch that changes linter or compiler config (`clippy.toml`, `rustfmt.toml`, the toolchain,
  `.cargo/config`, `deny.toml`, and others) or the `[lints]` tables of a `Cargo.toml`. A plain
  dependency bump passes. The owner can let a branch pass with `--allow-baseline-raise` or
  `--allow-config-change`; both are off by default. A deleted root `test_*.py` already stopped.
  The gates now run in `.claude/skills/merge-agent/gates.py`: a rename counts as a delete and an
  add (it hid a file from the ownership, test and config gates), paths with spaces or non-ASCII
  names are exact, and baselines and Cargo.toml lints are parsed as JSON or TOML. A file the gate
  cannot parse, a symlinked baseline, or a deleted or renamed baseline stops. So does a baseline
  number turned into a string. The user's git config (colour, an external diff, a textconv) no
  longer hides a removed test from the gate.
- `scripts/verify-changed.sh` runs clippy and the tests of the changed crates and their
  dependents in Docker, also on macOS, with short output.
- **The layer test keeps `lw-core` below `lw-config`:** the order gave them one rank, so
  `lw-core -> lw-config` passed. `config` now has a rank of its own, above `core`, and a bad-graph
  row fails that edge. The test is the enforced order; ARCHITECTURE §3.0 copies it.
- **CI checks each extension feature alone:** `scripts/ci.sh` and the GitHub job `test` run
  clippy with only `router-audit`, only `cve` and only `alerts`: once on the binary package
  (`-p linkwatch`, no test targets), once on all targets of the workspace. A feature forward
  whose absence still compiles is not seen.
- **Tests for the run–web seam and the report commands:** a taken web port, the order of the
  shutdown (store first, web last) and the first lines of `analyze`, `compare` and
  `support-report`. No change of behaviour.
- **Process checks use agent-kit:** `ak privacy` replaces `tools/privacy-check.sh` (all patterns
  are now in the untracked `.git/info/privacy-patterns`), `ak ratchet` replaces
  `tools/pattern-ratchet.py` (rules in `.agent-kit.toml`, baseline `ratchet-baseline.toml`), and
  `ak heavy` replaces the `CI_SLOTS` build slots of `scripts/ci.sh --docker`. GitHub CI has no `ak`,
  so these checks run on the host before each merge and in the pre-commit hook.
Refactors without a behaviour change (the golden snapshots are not changed).
- **Faster GitHub CI (task 0214):** the static musl builds and Debian
  packages are a job of their own (`static`) beside `test`. Both jobs have a cargo cache:
  registry and target apart, keyed on the rustc version and `Cargo.lock`, saved only from
  `master` after a prune with a size cap (`ops/ci-cache/prune.py`); the job `cache-purge` keeps
  the newest cache of each kind (`docs/ops/ci-cache.md`).
- **The whole code has the target architecture (task 0213; ADR 0007, W5 to W11; S1):** no
  user-visible behaviour changes and no golden file changes.
  - Analyzer (S1): the 40-field `IfAcc` is typed parts (`LinkAcc`, `RttAcc`, `RadioAcc`,
    `WifiCounterAcc`, `OwnLoadAcc`, `StallAcc`); `ingest` is a stage with its own state
    (`Ingested`) and tests; stage `episodes` gives `ClosedEp` and stage `attribute` makes the
    `Episode`, so `Episode.cause` is a `Verdict` (not an `Option`) and `Finding` has no `Default`.
    One `OwnTicks` struct carries the own-activity counters. One scan tail per path:
    `PathClassifier::feed` keeps the DNS memory, the live loop and `--reclassify` call the same
    function. `OwnActivity::scan_or_tail` is deleted. The TypeScript type of
    `ReportEpisode.cause` is `Verdict` (no `null`).
  - Crates: `lw-store`, `lw-live`, `lw-session`, `lw-tls`, `lw-notify`, `lw-security`, `lw-site`,
    `lw-speed`, `lw-router`, `lw-run`, `lw-check`, `lw-support-report`, `lw-web`; the root package
    is the binary (`main.rs`, `src/cli/`). The store imports no configuration crate and no live
    state (`Storage` is in `lw-model`; the writer tells a `Sink`). `run` imports no web: the
    binary gives it the web server as a `StartFrontend`. Crate list and rules:
    `docs/ARCHITECTURE.md` section 3.0.
  - Gates: each `clippy.toml` bans the methods and types that its crate must not use; the
    ast-grep bridge rules (`rules/`, `rule-tests/`, `sgconfig.yml`) and their CI steps are removed.
  - `site::resolve` and `Site::unit_view` are short functions now (`crates/lw-site/src/resolve.rs`).
  - Every library crate is in `crates/<name>/src/`; the size and pattern baselines are re-keyed
    to the new paths. The root `src/` holds the binary and the UI project (`src/web/ui/`).
- **Pattern ratchet counts the right code (tasks 0168, 0173):** the `#[cfg(test)]` scope of
  `tools/pattern-ratchet.py` now ends at the closing brace of the item, so prod code after an
  inline test item is prod (the prod sleep in `src/web/mod.rs` is no longer a test sleep). A file
  that its parent includes with `#[cfg(test)] mod x;` is test code (`src/web/demo.rs`: 3 sleeps
  now counted). An imported `sleep` (`use tokio::time::{sleep, timeout};`) is a hit. Raw strings,
  multi-line strings and block comments are blanked, so they hide no code and show none.
  New rule `test-wall-clock`: `Instant::now()`, `SystemTime::now()` or `.elapsed()` in test code
  (34 today, in the baseline). The fix text says to count the work, or to run it in a thread and
  wait 1000 times the linear time. The unbounded wait in a test is not encodable by a regex.
- **Hooks: guard bypasses, heredoc false block, Stop hook that cannot trap (task 0181):**
  `guard_git.py` now sees a git command behind `timeout`, `setsid`, `eval`, `env -S`, `find -exec`,
  `xargs git` (the words piped in count), a variable set earlier in the line (`g=git; $g ...`), a
  substitution (`$(echo git)`, `$(which git)`, also inside double quotes) and `git -c alias.x=...`.
  It also blocks `git checkout <rev> <path>`, `git switch -f|--discard-changes`, `git rm -f`
  (not with `--cached`), and a push with `--mirror`, `--delete`, `-d`, `--prune` or a `:ref`
  refspec (not with `--dry-run`). A heredoc body is text, so a doc line `git reset --hard` is no
  longer a false block; a body that a shell reads, or an unquoted body with `$(...)`, is still
  checked. `stop-verify.sh` allows the stop when `stop_hook_active` is true and after 2 blocks in a
  row per session and agent. `verify-fast.sh` runs clippy only on a Linux host and no longer runs
  a `cargo check` probe that compiled the dependencies on every Stop on the Mac.
- **Doc path ratchet (task 0177):** `tools/check-doc-paths.py` fails when a backticked path in
  `AGENTS.md`, `docs/*.md` or `docs/process/*.md` (ADRs and task files are history) starts with
  `src/`, `crates/`, `tools/`, `scripts/`, `docs/`, `.claude/` or `.github/` and does not exist.
  It names the doc, the line, the path and the fix. The 8 misses of today are in
  `tools/doc-paths-baseline.json` and may only shrink; a deliberate miss has an inline
  `<!-- doc-path-allow: <reason> until YYYY-MM-DD -->`. It runs in CI job `gates` and
  `scripts/ci.sh`; `tools/check-trailers.py` guards the baseline like the others.
- **Lints replace two ratchet rules, and `#[allow]` is denied (task 0167):** the rules `unwrap`
  and `unsafe` of `tools/pattern-ratchet.py` are gone; clippy `unwrap_used` and
  `unsafe_code = "forbid"` already enforce them (the 14 `unwrap` baseline hits were test-only
  code). `unsafe_code = "forbid"` is now one workspace lint, not a line in each crate root.
  `allow_attributes = "deny"` is a workspace lint: the 8 `#[allow]` and 5 `cfg_attr` allows
  became `#[expect(..., reason = "...")]`, so an attribute that is not needed fails the build.
- **Audit of the agent context files (task 0160):** `AGENTS.md`, `docs/process/coordinator.md`,
  `docs/process/rules-map.md`, the agent files and the two skills keep only what an agent cannot
  see in the code. Lines that restate the code, repeat another line, tell history, or state a rule
  that a gate enforces with a message that names the fix are gone; capitals are gone too. The
  privacy, secret and lab rules of `AGENTS.md` are unchanged. Every removed line is a row of
  `docs/process/context-audit-2026-12.md`. `AGENTS.md` plus `CLAUDE.md` go from 6136 to 5375
  bytes; `tools/agent-context-budget.json` goes from 6153 to 5644.
- **lw-core and lw-sense: `unreachable_pub` is on (task 0165):** 30 needless `pub` items became
  `pub(crate)` (5 named in the review, 25 reported by the lint); 0 lines deleted, none was dead.
  The lint is `#![deny(unreachable_pub)]` in both `lib.rs`; no `allow`. A new unreachable `pub`
  item now fails the build.
- **Coordinator rules follow WORKFLOW (task 0161):** `docs/process/coordinator.md` gets the `WIP:`
  line in the brief template (first commit within about 10 minutes), the restart of a worker killed
  by a usage limit (rule 8), one worker for a chain of dependent tasks (rule 3), at most 2 review
  rounds with one re-check model and review reports as files (rule 5), the four Counts (rule 9)
  and the freeze of new process mechanisms until 2026-12-16 (rule 12). The rules map has a row
  for rule 12. The `gates` job of GitHub CI runs the scenario check, as `scripts/ci.sh` does.
- **Hooks: no lost work, Stop hook, `Rejects:` line (task 0159):** `guard.sh` blocks
  `git reset --hard`, `git clean -f`, `git checkout --` and `.`, `git restore` without `--staged`,
  and `git stash drop|clear` in every checkout (also behind `git -C`, `env`, `sudo`, `sh -c`); the
  message says to commit or `git stash push`. `reset --merge`, `clean -n`, `checkout -b`,
  `restore --staged` and `stash push|pop` stay allowed. The `Stop` and `SubagentStop` hook
  `stop-verify.sh` runs `scripts/verify-fast.sh` (fmt, task files, hook tests, privacy check,
  clippy where the host compiles) in a linked worktree and refuses to finish on a failure. The brief
  template and `/brief` have a `Rejects:` line: one check that fails on the likely wrong fix.
- **`core-no-tokio` ast-grep rule deleted (task 0164):** 61 lines (`rules/core-no-tokio.yml`, its
  rule test). Cargo enforces it: tokio is not a dependency of `lw-model` or `lw-core`
  (`cargo tree` shows none), so `tokio::` does not compile there (ADR 0007).
- **Rules map and correct pass (task 0158):** `docs/process/rules-map.md` names what enforces each
  rule of AGENTS.md "Ways to hurt yourself" and of the coordinator rules (29 rows; 14 are
  `judgment`, each with a failure example). It also lists 12 classes of review findings with their
  evidence and the level that can encode them. Eight new task files (0171-0178) encode the classes
  that have no task. AGENTS.md has one pointer line to the map; `HANDOFF.md` "Counts" lists the
  checks born from review.
- **Pattern ratchet in CI (task 0157):** `tools/pattern-ratchet.py` counts `.unwrap()` in prod code,
  `thread::sleep` and `time::sleep` in tests, `#[allow(` and `unsafe` per file against
  `tools/pattern-baseline.json`. A file may not get more. The message names the rule, the file,
  `+N` and the fix. An exception on one line has a reason and an end date. A larger baseline
  needs the `Baseline-change:` trailer (`tools/check-trailers.py`).
- **Agent workflow hardening (audit):** `guard.sh` blocks force push in every spelling
  (`-f`, `-uf`, `+refspec`, `env git`, `/usr/bin/git`, `git -c k=v`, a second line, `sh -c`) and
  push, merge or rebase whose directory is an agent worktree (after `cd`, with `git -C`, or found
  by git). `merge.sh` checks file ownership (`--owns <brief>`) and removed tests before the
  merge, undoes a merge with red CI, and unlocks a worktree before it removes it; its tests run in
  CI. `format-rs.sh` reads the edition from `Cargo.toml`. A `PreCompact` hook writes a git
  snapshot to the git dir. Reviewer agents are read-only (no `Bash`). Review, night and deploy
  rules in docs/process/coordinator.md; `tools/agent-metrics.py`; `.agent-kit.toml` for `ak`.
- **Coordinator tools:** `/merge-agent` and `/brief` skills, `golden-diff-explainer` and
  `privacy-auditor` agents, a trailer check after each commit (Claude Code hook), and
  `merge=union` for this file (docs/process/coordinator.md, "Tools").
- **Review nits (L10):** the unused `dns::query`, and `serve` and `IncidentFacts::new` (tests
  only), no longer sit behind `allow(dead_code)`. The report episode list reverses the one
  `time_order` instead of sorting again, and a test pins the order. The doc of the line cap says
  that its count is an estimate.
- **Cargo workspace, first two crates (W1, W2; ADR 0007):** the root package is still the
  `linkwatch` binary; `default-members` makes `cargo test`, `clippy` and `build` at the root cover
  every crate. `crates/lw-model` holds the shared types, `Msg` and `msg!`, `freq_to_channel`,
  `subnet_cidr` and the `[classify]` settings; ts-rs sits behind its `ts` feature and the
  bindings do not change. Its `clippy.toml` bans the clock, files, the environment and
  subprocesses. `crates/lw-config` holds the configuration; it no longer imports `classify`,
  `router` or `check` (`HttpUrl` and the readiness risk codes moved into it). The host clock
  readers `mono_ns` and `boot_ns` moved from the model to the adapter `src/clock.rs`.
- **Cargo workspace, the pure core crate (W3; ADR 0007):** `crates/lw-core` holds `classify`,
  `analyze`, `verdict` and `compare` and depends only on lw-model, so a core import of a service,
  adapter or extension does not compile. `compare` takes `SessionResult`, now a plain type of
  `analyze`, and no longer imports `session`. The golden and perf tests read files, so they moved
  unchanged to `src/session/analysis_tests/`. Its `clippy.toml` bans the clock, files, the
  environment and subprocesses. The ast-grep upward-import rules are gone (the crate boundary
  replaces them); the purity rules check lw-core. The bindings do not change.
- **Cargo workspace, the sensing adapters crate (W4; ADR 0007):** `crates/lw-sense` holds
  `probe`, `link`, `wifi`, `host` and `lan` and depends only on lw-model, so a sensing module
  cannot import a service, the store or an extension, and lw-core does not depend on it.
  `HostMonitor::sample` takes the free disk bytes from the caller (the store adapter does the
  statvfs). libc, netlink-sys and socket2 moved with the code.
- **Local CI checks what GitHub checks (G13):** `scripts/ci.sh --docker` runs the commit trailer
  check on the host before the container starts, installs the hygiene tools into the target
  volume instead of skipping them, and ends with `passed with N skipped gates` when `OFFLINE=1`
  skips some. The clippy ratchet is replaced by two deny lints, `unwrap_used` and `expect_used`;
  lossy casts are no longer checked (ADR 0008).
- **Clippy ratchet (G9, replaced by G13):** `dbg!`, `todo!`, `unimplemented!` and an `#[allow]` without a `reason`
  are errors (`[lints.clippy]`). `tools/clippy-ratchet.py` counts `unwrap`, `expect` and the lossy
  casts per file outside tests in `tools/clippy-baseline.json`; a count may only shrink, and
  growth needs a `Baseline-change:` trailer. It reuses the one clippy run of CI.
- **One definition each:** "path state is bad" (`classify::is_bad`), "wired path without link"
  (`classify::is_no_link`, `lacks_link`) and the median (`classify::median_of`, used by
  `classify::median` and by the analyzer) are used by the classifier, the analyzer, `run/tick.rs`
  and `session/`. The DNS rule "a failure counts from the 2nd in a row, our own load does not
  count, no carrier clears it" is one type, `classify::DnsMemory`, used by the live loop and by
  `--reclassify`; the number is `classify::limits::DNS_FAILS_TO_COUNT`. The router-log window
  is `analyze::router_log_near` (also used by the support pack, which had a hard-coded 120 s).
  The evening hours are `EVENING_HOURS` everywhere (the literal `18..24` is gone).
- **`compare` no longer imports `site`:** `RfPathEstimate` is defined in `compare`, and
  `Site::attach_rf` (called by the support pack and the web) replaces `compare::attach_site_rf`.
- **Web tests sit next to the code:** `web/tests.rs` is split into `web/api/tests/<tab>.rs`
  (one file per tab) and `web/test_util.rs`; the `#[cfg(test)]` re-export block in
  `web/api/mod.rs` is removed.
- **CI:** clippy (`--all-targets -D warnings`) and `cargo test` also run with
  `--no-default-features` (`.github/workflows/ci.yml`, `scripts/ci.sh`), so the
  `cfg(not(feature))` tests run.
- **Determinism and locale gates (G7):** the tests run a second time under `TZ=Pacific/Chatham`
  and `LC_ALL=tr_TR.UTF-8` (`scripts/ci.sh`, `ci.yml`). New `proptest` tests (dev-dependency):
  `classify::verdict` never panics and ignores the order of the paths; the analyzer report is
  the same for any interleaving of two interfaces; the session reader drops a line of any bytes.
  `scripts/check-ui.mjs` fails when a `msg!` code or a `verdict::CODES` code has no EN or UK
  key, and when `locale_uk.ts` or a Rust source has one of the letters ы э ъ ё.
- **Perf tests for the live report (R9):** ignored tests write a 7-day session to disk with the
  store writer and time `session::load` and `LiveSession`
  (`cargo test --release perf_tests -- --ignored --nocapture --test-threads=1`).
- A Wi-Fi record no longer sets the frequency that the sample stage reuses for samples without
  one. A full load never used it (the Wi-Fi stream is read after the samples), so no result
  changes; the live reader needs the result not to depend on the order of the streams.
- Two stale comments are corrected (`verdict/mod.rs`, `analyze/mod.rs`: the analyzer keeps
  per-tick vectors, so its memory grows with the session).
- **Gate bypasses closed (G12):** the upward-import rules judge every path from the crate root,
  `super::` chains and globs included (one rule per depth; debt allowed only in its own file);
  `tools/check-rule-globs.py` fails when a core rule matches no file or a core file misses a rule;
  the clock rule catches aliases, jiff and `.elapsed()`, new rules ban `std::env` and
  `std::thread`, the fs rule bans `Path::exists`/`metadata`/`read_dir`; clippy bans
  `Command::new`. The trailer check also covers fixture inputs and `golden_tests.rs`, treats a
  baseline re-key as no growth, fails on an unknown or empty push range, and master runs are no
  longer cancelled. Proptests use a fixed seed in CI; `scripts/ci.sh` prints its trailer range
  and checks generated files without `.git`. ADR 0008.
- **CI gates for the pure core and for golden changes (G5, G6):** ast-grep rules (`rules/`,
  `sgconfig.yml`, tests in `rule-tests/`) fail on a clock, `std::fs`, tokio, a socket, a
  subprocess, or an import of a service, surface, adapter or extension in `model`, `classify`,
  `analyze`, `verdict` and `compare` (test code is not checked). The four imports that exist
  today are an explicit allowlist, removed by the workspace split (W1, W2, W3).
  `tools/check-trailers.py` fails a commit that changes golden files without a
  `Golden-change:` trailer, or grows `tools/size-baseline.json` without `Baseline-change:`.

## [0.13.0] - 2026-11-28

Behaviour changes for accuracy (docs/ARCHITECTURE.md, step R8). Golden snapshots change; see
each item.

### Changed
- **Mixed layer verdict:** new verdict `mixed` (Mixed problem). `classify::verdict` returns it
  when paths fail at different layers at the same time (for example Wi-Fi cannot reach the
  router while the cable reaches it but not the internet), and when both Wi-Fi and a cable
  fail next to a good path. Before, the first case gave `line_problem` and the second gave
  `unknown`. Wi-Fi `LanDown` with a cable `IspDown` now gives `mixed`, not `line_problem`.
  The verdict has English and Ukrainian text in the web UI, the advisor, the incident counts
  line and the support pack. The headline ties go to the concrete layer, never to `mixed`.
- **Long Degraded is a finding:** a path that stays `Degraded` (loss or high latency, not
  down) for one unbroken run of 5 min or more, or for 5 % of its ticks (and at least 1 min in
  total), now gets a quality finding `f_degraded` in the findings list. It is not an episode,
  so incident counts and availability do not change. Ticks during the monitor's own speed
  tests, scans, overruns and heavy own traffic do not count. The limits are in
  `analyze/limits.rs`. `IfaceReport` has the new fields `degraded_ticks` and
  `degraded_longest_s` (omitted when zero).
- **Headline counts only network-caused incidents:** the dominant cause in `verdict::headline`
  now counts an episode only when its attribution is `network`, `network_despite_host` or
  `mixed`. Episodes with `observer_likely`, `observer_confirmed` or `inconclusive` never set the
  headline layer (before, only origin `observer` and load-provoked episodes were skipped).
  `expect.json` of the golden sessions now also holds the headline.
- **Onset state:** `Episode` has the new field `onset_state`, the first bad state of the
  episode. It differs from `state` (the state that names the episode) when the failure moved,
  for example `WanDown` first and then `LanDown`. The Markdown outage table shows
  `LanDown (started as WanDown)` and the web incident row shows a "started as …" badge, only
  when the two differ. The web report API has the same field. `expect.json` of the golden
  sessions holds it too.

### Fixed
- Headline: drops only during our own speed test give `all_ok_load` ("N drops during our own
  speed test excluded"), not "no drops recorded".

## [0.12.0] - 2026-11-28

Refactor to the target structure in `docs/ARCHITECTURE.md` (steps R0–R7). Reports, verdicts
and the web API are the same as in 0.11.1; the golden snapshots did not change.

### Changed
- **Golden tests (R0):** `expect.json` also checks episode state, end, confidence and blinds,
  causes, Observer Trust and session-wide blinds. New `snapshot.json` holds the whole report.
- **One session loader (R1):** `session::load` serves `analyze`, `compare`, `support-report`
  and the web. The web line limit is a documented load option.
- **One verdict headline (R2):** `verdict::headline` replaces the web-only verdict text code.
- **Analyzer stages (R3):** `Analyzer::finish` calls named stages in `analyze/stages/`
  (episodes, cross-path cause, context, facts, incidents, masking, observer, summary).
- **Classifier limits (R4):** every classifier threshold is a named constant with a reason in
  `classify/limits.rs`.
- **Modules (R5–R7):** check code in `check/`; router, audit, advice and CVE code in `router/`;
  the web API split by tab in `web/api/`.

### Added
- Cargo features `router-audit`, `cve`, `alerts` (all on by default). Without `cve` and
  `alerts` the build has no TLS stack. CI builds `--no-default-features`.

## [0.11.1] - 2026-11-28

### Fixed
- Episode state: the failure nearest to the user names the episode when it holds at least
  25 % of the bad ticks (a router reboot: gateway down, then a long WAN reconnect, is a
  router problem). Before, the most frequent state won, and a tie went by the alphabetical
  order of state names (`lan_down` vs `wan_down` gave `internet_problem`).
- The golden test fails when no fixture runs, instead of a silent pass.

### Changed
- `docs/INSTALL.md`, README: install from the release files (`.deb`, `.tar.gz`, checksums).
- `scripts/ci.sh`: own cache volume (`TARGET_VOLUME`), not shared with other containers.

## [0.11.0] - 2026-11-28

### Added
- `analyze`, `compare`, `support-report --reclassify`: replays the current classifier over the
  recorded probe results, so classifier fixes reach old sessions. On a real DOCSIS night a
  dual-path drop recorded as `line_problem` (ISP hop never answered echo) becomes
  `internet_problem`. Golden tests check both ways (`expect-reclassified.json`).
- **Masking phase 2 (session-wide limits):** power-save share (M4), monitor gaps (M9), a
  polluted observer caps every network confidence at `medium` (M10), own heavy traffic in the
  evening (M13) and frequent own evening speed tests (M6) are listed once in "Session-wide
  limits" (Markdown) and under the KPI tiles (web).

### Changed
- Observer Trust: Wi-Fi power-save under 5 % of the session is `caution`, not `polluted`
  (same tolerance as the session-wide limit).

## [0.10.1] - 2026-11-28

### Fixed
- A package upgrade no longer starts a new session when only settings that do not change the
  measurement differ (speed tests, web, alerts, advisor, new default sections). The session
  continues and records a `config changed: …` note. A new probe interval, target, interface or
  classifier setting still starts a new session.

## [0.10.0] - 2026-11-28

### Added
- **Readiness advisor** ([docs/ADVISOR.md](docs/ADVISOR.md)): `linkwatch check` ends with
  GO / GO WITH CAVEATS / NO-GO, one top action, and for every caveat the conclusion it spoils,
  its evidence and threshold. `[advisor] accept = [...]` silences an accepted risk (blocking
  items cannot be accepted). During a run, Wi-Fi power-save turning on and the clock losing
  NTP sync are reported once per session (`HostAlertKind::ClockUnsynced` is new).

### Changed
- The analyzer indexes events and time series by time: a session with 54 000 events and
  2 000 episodes analyzes in 0.18 s instead of 1.9 s.
- axum 0.8 (route syntax `/{id}`), md-5 0.11.
- `scripts/make-fixture.py` also redacts host names in free text, session ids (they carry the
  point id) and device make/model.

## [0.9.0] - 2026-11-28

### Added
- **Masking (phase 1):** an incident that only one Wi-Fi path saw, with a very busy channel or a
  weak signal and nothing independent, is `inconclusive` for the router and the line
  (`Finding.blinded`); an unsynchronized clock stops router-log matches from counting as
  evidence. See docs/INCIDENT-ATTRIBUTION.md section 10 (M1, M2, M3, M5, M11).
- **Golden tests:** `testdata/golden/<session>/expect.json` is compared with a fresh analysis;
  `scripts/make-fixture.py` slices and redacts a real session (self-check for MACs, private
  IPs, SSIDs, ids); real fixtures stay local in `testdata/golden/local-*`.
- `[classify] debounce_s` / `window_s`: the classifier is time-based, so profiles with other
  probe intervals keep the same meaning. The tick keys still work and are deprecated.
- A week-long synthetic session benchmark (`perf_tests`, ignored by default).

### Fixed
- A cable unplugged long ago no longer turns a later Wi-Fi drop into `router_problem`
  (a wired path counts only within 15 s of losing link).
- The ISP hop search backs off to 10 min while no hop answers.

### Changed
- The live web report is rebuilt at most every 5 min; its verdict headline always follows the
  live verdict.

## [0.8.0] - 2026-11-28

Fixes from an independent review. Verdicts first, no new features.

### Fixed
- Live verdict: an interface that never had link (an unused Ethernet port) no longer turns a
  Wi-Fi drop into `router_problem`; single-path outages now send alerts.
- A gateway that never answers ICMP no longer makes every internet outage a `lan_down`
  (router) incident.
- `degraded` needs at least two lost gateway probes in the window (one lost ping is noise).
- The ISP first hop is used only when it answers echo. Many ISP access routers (seen on a
  real DOCSIS line) never do, and every internet outage was then blamed on the line. A private
  hop that answers within 1 ms of the gateway is a second home router and is skipped; CGNAT
  hops count as ISP equipment.
- Detective: `host_s` ignores contradicted suspects (no more `mixed` with 0 s of network);
  observer results get a real confidence; all thresholds are named with reasons.
- Docs and packaging: the sysctl file now really sets `ping_group_range`; host-wide ARP and
  `rp_filter` effects are explained; the TLS comment lists webhooks; `calibrate` says its
  file is informational; a "Before 1.0" roadmap.

### Changed
- Speed tests are light by default: every 6 h, at most 50 MiB per test (about 200 MiB per
  interface per day instead of several GB). The evening speed-up stays as an option.
- Host alerts are typed (`HostAlertKind`, optional `iface`); old session files still parse.
  Router WAN status uses one helper; engine time windows are named constants.

## [0.7.0] - 2026-11-28

### Added
- **Incident detective** (`src/analyze/attribution.rs`, [docs/INCIDENT-ATTRIBUTION.md](docs/INCIDENT-ATTRIBUTION.md)):
  each incident gets a graded attribution (`network`, `network_despite_host`, `mixed`,
  `observer_likely`, `observer_confirmed`) from the scope, dose, timing and counter-evidence of
  ten host effects, the seconds explained by the host and by the network, an evidence list,
  what would change the result, and likely network causes (router reboot, WAN down, router
  log, AP disconnect, channel switch, carrier loss, roam, DHCP, weak signal, busy channel).
  Shown in the web report incident rows and the Markdown outage table; 34 scenario tests and
  5 end-to-end tests.
- `linkwatch check --deep`: timer jitter, loopback RTT, CPU/IO pressure (PSI) and a per-interface
  path proof (replies must arrive on the interface that sent the probe).
- `linkwatch calibrate [--seconds N]`: idle baseline of every path (gateway RTT p50/p95/p99,
  loss, NIC errors) and timer jitter, written to `<data_dir>/calibration.json`.

### Changed
- `scripts/ci.sh` runs the CI checks locally or in Docker; clippy is clean with `-D warnings`.
- Release archives include `docs/INSTALL.md`.

### Fixed
- A small host effect no longer hides a long network outage, and a host effect that
  cannot cause the symptom (a Wi-Fi scan beside a cable outage, a driver reset after the
  outage began) no longer excludes it. Removed checks for host alerts that were never emitted.
- Clock sync with chrony: the daemon is asked for its real state (stratum, offset, max error)
  over its read-only UDP command port, so a running but unsynchronized `chronyd` is reported.

## [0.6.0] - 2026-11-28

### Added
- Step-by-step install guide: [docs/INSTALL.md](docs/INSTALL.md).
- `linkwatch check` reads host settings that can imitate network faults (no root needed):
  per-interface `rp_filter`, cable speed/duplex and NIC CRC errors, USB/PCIe power control,
  active VPN/tunnel interfaces, conntrack fill and container bridges, two network managers,
  blocked Wi-Fi radio, Bluetooth on 2.4 GHz, random MAC address, MTU < 1500, equal
  default-route metrics, local-only DNS resolver, Wi-Fi country `00` (nl80211 `GET_REG`)
  ([docs/HOST-ISOLATION-SCENARIOS.md](docs/HOST-ISOLATION-SCENARIOS.md) `H13`–`H24`).
- Analyzer: the host's own traffic above 10 Mbit/s or 2000 packets/s (new `Sample.pkt_delta`) outside the speed test is not counted as
  stalls, and short unconfirmed drops in that time are observer incidents
  (`self_traffic_s`, `self_traffic_stalls`, finding `o_self_traffic`).

- **Observer Trust Score** per session (`clean | caution | polluted` with reasons) in the
  analyzer report, the Markdown report and a KPI tile of the web report; a polluted observer
  lowers support-pack readiness (`warn_observer_polluted`).

## [0.5.0] - 2026-11-28

### Added
- **New web UI** with four views: Now (verdict hero, path strip, path rows), Sessions (session list,
  report, timeline, incidents, compare of 2–8 sessions), Map (measurement dialog, RF ray through
  walls), Diagnostics (recommendations, Wi-Fi, router, observer, audit). Phone layout with bottom
  navigation. See [docs/UI-DESIGN.md](docs/UI-DESIGN.md).
- **Translatable server messages:** verdict sentence, advisor items, analyzer findings, patterns,
  incident context and compare notes carry a stable `code` + `args` (`Msg`); the UI shows them in
  English or Ukrainian.
- `[web] view = "token" | "open"`: open read-only viewing while changes still need the token.

### Fixed
- `GET /api/router/audit` no longer probes the network; probes need `POST` with the token.
- Live session report is reused for 30 s and built once for parallel viewers.
- CVE query sanitizer keeps word breaks and `+`; analyzer reports roam/channel context.
- The advisor never says "no issues" while the live verdict shows a failing path.

## [0.4.0] - 2026-11-27

### Added
- **Multi-language Web UI (`i18n`):** Extensible translation registry (`en`, `uk`) with automatic browser language detection, `localStorage` persistence, and zero external dependencies ([docs/I18N.md](docs/I18N.md)).
- **Router Diagnostics Module:** Read-only local adapters (`upnp`, `snmp`, `tr064`, `openwrt`, `mikrotik`, `http`), SNMP interface error counters (`IF-MIB`), gateway LAN port risk inspection, and RFC1918/loopback SSRF guards.
- **Vulnerability & Advisory Checks:** Manual on-demand CVE + CISA KEV lookup (CIRCL + NIST NVD 2.0 + offline `cve-bundle.json[.gz]` fallback), CPE query normalization, version comparison, and rule-based Wi-Fi/security/router advisor (`/api/advice`).
- **Passive Wi-Fi Security IEs:** Parses RSN (`WPA2`, `WPA2/WPA3`, `WPA3`, `TKIP`, `WPA`, `WEP`, `Open`), `WPS` beacon presence, and `PMF` flags in `nl80211` scans.
- **Session Report Preview, Export & Multi-Session Compare:** Live/historical `/api/report`, downloadable `/api/report/export?format=md|json`, and `/api/compare?sessions=...`.
- **Site Layout Walls, Doors & RF Loss:** Wall materials (`concrete`, `brick`, `drywall`, `glass`, `wood`), door swings/kinds, vertical neighbor overlays (`above`/`below`), and 5 GHz RF obstacle loss estimation (`RfPathEstimate`).
- **Alert Notifier & Preflight Extensions:** Optional `[alerts]` webhook / `ntfy` notifications on sustained outages and security events; `linkwatch check` gateway port & UPnP readiness checks.
- **Multi-Arch Releases & CI:** Automated CI + tagged release workflow producing static musl `.tar.gz` binaries and `.deb` packages for `amd64` and `arm64`.

### Changed
- License migrated to **PolyForm Shield 1.0.0**.
- Dependency stack switched to pure Rust TLS/crypto (`rustls` + `rustls-rustcrypto` + `snmp2` crypto-rust) for zero-C cross-compilation.
