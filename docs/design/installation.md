# Installation, start, update and removal on each platform

Status: accepted by the owner, 2026-12-23 (the recommendation of each decision in section 1).
It is the base for tasks 0409, 0410, 0411 and 0430. It changes no code and no task file.
External facts have a source number, for example [[a1]]. All sources were read on 2026-12-23.
"Not verified" means that no primary source or test was found. Click counts of a design are targets, not measurements.

The reader of the product here is a **person**: no terminal, no knowledge of networks.

## 1. Decisions for the owner

| # | Question | Options | Recommendation and main reason |
|---|---|---|---|
| D1 | Pay for signatures? | a) Nothing. b) Apple now, 99 USD per year. c) Apple when the Mac observer records and I7 passes; Windows later. d) Apple and Windows now, about 250 to 400 USD per year | **c.** Today there is no Mac or Windows program to sign. An account that waits costs money and gives nothing |
| D2 | Who starts the first measurement? | a) As today: a command. b) The person opens **linkwatch** in the menu; this starts it. c) The Linux package starts it | **b.** One action starts the measurement and shows the page. The person agrees to the traffic by this action. On macOS and Windows the installer has the same text and starts the service |
| D3 | How does a person hear about a new version? | a) As today: GitHub or a feed. b) The page shows the version and has a link; the person opens it. c) A daily check, off by default | **b.** linkwatch still sends nothing. The rule "no check for new versions over the network" stays true |
| D4 | Raspberry Pi: what do we give? | a) Only the `.deb`. b) An image; Raspberry Pi Imager sets the Wi-Fi. c) An image with our own Wi-Fi setup page | **b.** linkwatch never touches the Wi-Fi password. Option c needs an access point and a password form that we must protect. This changes task 0430 |
| D5 | First sign-in on a Pi without a screen? | a) SSH and a command. b) The person writes a password into a text file on the card. c) The first browser in the home network becomes the owner for 10 minutes | **b.** It needs no terminal, and only a person who holds the card can do it. With c, any device in the network can be first |

If the owner says yes to all: the cost today is 0. The next cost is 99 USD, at task I8.

## 2. State today

| Platform | What exists and works | What is not proven or not there |
|---|---|---|
| Linux, `.deb` | Release 1.1.1 has it for amd64 and arm64. It makes the user (`packaging/deb/postinst:9`), the data folder (`:24`) and the web token (`:33`). It enables the service (`:50`) and does not start it (`:59`). An update restarts a running service (`:65`) | The release workflow never starts the packaged program (task 0765). No person has clicked the menu entry (task 0601) |
| Linux, `.rpm` | Built by `.github/workflows/release.yml:82-103`, for releases after 1.1.1 | Tested only in containers (task 0597). No signature |
| Linux, no package | `deploy/install.sh`, with `--uninstall` (`:17`) | For technical persons only |
| Raspberry Pi | The arm64 `.deb`. Task 0597 ran it in arm64 containers | **The arm64 build was never started on a real Raspberry Pi** in any record that we found. Load and card wear are not measured (task 0601). There is no image |
| macOS | Some crates pass a type check in CI (`.github/workflows/ci.yml:250`, `:283`) | No observer: `run` refuses to start (`crates/lw-run/src/lib.rs:238`). No package, no service, no signature |
| Windows | The same type check | The same. Also: no protection of the token file (`crates/lw-config/src/credentials.rs:135`). No Windows computer; tasks 0680 and 0681 are blocked |

Other facts that the design uses:

- `packaging/linkwatch.desktop` opens `http://127.0.0.1:8080/`. The page then asks for a token. The person needs a terminal to get it.
- The service is enabled at the installation. So it starts at the next boot, also when nobody started it.
- The default speed test loads at most 50 MiB per interface, four times a day (`packaging/linkwatch.toml`). For two interfaces this is at most 400 MiB per day.
- The packages have `SHA256SUMS.txt`. They have no signature and no proof of origin.

## 3. The path of the person

Counts start on the download page and end at the first measured second.
"Password" is the password of an administrator of the computer. Typed text is not a click.

| Platform | Clicks | Commands | Password prompts | State |
|---|---|---|---|---|
| Linux today | 0 | 9 | 1 or more | Counted in `docs/INSTALL.md` |
| Linux design (I1) | 3 | 1 | 2 | Target |
| macOS design, signed (I8) | 5 | 0 | 1 | Target |
| macOS design, unsigned (I7) | about 10 | 0 | 2 | Target, for testers |
| Windows design, signed (I11) | 5, or 7 with SmartScreen | 0 | 1 UAC question | Target |
| Windows design, unsigned (I10) | 7, or impossible | 0 | 1 UAC question | Target, for testers |
| Raspberry Pi design (I13, I14) | about 15 | 0 | 1, on the computer that writes the card | Estimate |

### 3.1 Linux with a desktop

**Today.** Nine commands: find the CPU type, set the version, download, download the sums, check the sums, install, `check`, start, show the token.
Then the person opens the page and pastes the token. The number of `sudo` prompts depends on the system.

**Design (D2 b).**

1. Click the file for this computer on the download page. (1 click)
2. Open a terminal and run `sudo apt install ./<file>` or `sudo dnf install ./<file>`. (1 command, 1 password)
3. Open the application menu and click **linkwatch**. (2 clicks)
4. A window says what will be sent and asks for the password. (1 password)
5. The service starts. The browser opens the page, already signed in.

Step 2 still needs a terminal. A double click on a `.deb` is not a safe promise.
In 2024 Ubuntu App Center did not install local `.deb` files, and Canonical planned to add it [[u1]]. For 26.04: not verified.
The download page can say "or double-click the file" only for a desktop where a person tested it.

The first measured second comes after step 4, not after step 5. The browser is not part of the measurement.

A Linux computer without a desktop keeps the path of today.

### 3.2 macOS

**Signed package.**

1. Click the `.pkg` on the download page. (1 click)
2. Open the file. (1 click)
3. Read what linkwatch sends and how much. Click **Continue**. (1 click)
4. Click **Install** and type the name and password of an administrator. (1 click, 1 password)
5. The service starts. The browser opens the page, already signed in.
6. Click **Close**. (1 click)

macOS can show a notice about a new background item. Its text and its effect on this package: not verified.

**Unsigned package.** Gatekeeper stops step 2. Apple gives this path [[a1]] [[a2]]:

1. Try to open the file. macOS refuses. Close the message.
2. Open **System Settings**, then **Privacy & Security**.
3. Scroll down and click **Open Anyway**. The button is there for about one hour after the attempt.
4. Confirm, and type the login password.
5. Continue with step 3 of the signed path.

Apple tells its users not to do this: it calls it the most common way to get malware [[a2]].
A computer that an organization manages can hide this setting [[a1]].
So the unsigned package is for testers only. The download page does not offer it to a person.

**The person is not an administrator.** The installation is not possible without an administrator.
An administrator types their own name and password at step 4 on the same account. After that, the person needs no administrator to read the page.
We do not make a second version for one account: it stops at logout, does not measure before login, and does not get automatic access to the local network (MF35 in [platform-facts.md](platform-facts.md)).

**No Location permission.** The installation and the measurement work. linkwatch never asks for the permission in the first version.
Missing are the Wi-Fi name, the address of the access point and the country. Signal, noise, rate and channel stay (MF31).
The page says "not permitted", not "no Wi-Fi". Task 0761 decides how two sessions are the same network without a name.

### 3.3 Windows

**Signed installer.**

1. Click the `.msi` on the download page. (1 click)
2. Open the file. (1 click)
3. Read what linkwatch sends and how much. Click **Install**. (1 click)
4. Windows asks for permission (UAC). Click **Yes**. A person who is not an administrator needs the password of one. (1 click)
5. The service starts.
6. Click **Finish**. "Open linkwatch" is selected, so the browser opens the page, signed in. (1 click)

**SmartScreen.** A new file has no reputation, also when it is signed. SmartScreen can then show "Windows protected your PC".
The person clicks **More info**, then **Run anyway**: 2 more clicks. The source names only the second one. With a signature the window shows the name of the publisher.
Without a signature the publisher is unknown, and each new version starts with no reputation [[m2]].

**Smart App Control.** On a Windows 11 computer where it is on, an unsigned file without reputation is blocked [[m2]].
If the person can permit one file: not verified. We do not tell a person to turn this protection off.

### 3.4 Raspberry Pi

The person needs a Pi, a power supply, a card, and another computer with Raspberry Pi Imager.

1. Download the linkwatch image. Do not unpack it.
2. In Imager, select the Pi model, the linkwatch image and the card.
3. In the settings of Imager, type a computer name, for example `linkwatch`, a user name and a password. For Wi-Fi, type the network name and its password.
4. Write the card. Imager can ask for the password of the computer.
5. Take the card out and put it in again. Open the drive that appears.
6. Open `linkwatch-password.txt`. Type a password for the linkwatch page, 16 characters or more. Save and eject.
7. Put the card into the Pi. Connect the network cable. Connect the power.
8. Wait. The time of the first boot is not measured. linkwatch starts to measure without a visit to the page.
9. On a phone or computer in the same network, open `http://linkwatch.local:8080/`. Type the password.

Two facts are open. It is not verified that Imager offers its settings for a custom image file.
A list file (custom repository) with `init_format` does offer them for the official images [[r1]] [[r2]]. Task I13 tests both ways first.

### 3.5 Update

| Platform | Steps of the person | What happens to the session |
|---|---|---|
| Linux | Download the file; run the same command as at the installation | A running service restarts and continues. A stopped service stays stopped |
| macOS | Download and open the new `.pkg`; the same clicks and password | The installer stops the service, changes the files and starts it again |
| Windows | Download and open the new `.msi`; the same clicks | The same |
| Raspberry Pi | SSH and the Linux command. **There is no path without a terminal in the first version** | As Linux |

A new card image is not an update: it deletes the recorded sessions on the card.
A button "Install update" on the page is refused. It gives administrator rights to a page that the network can reach.

**Update while a session of 7 days records.** The session continues, and no recorded data is deleted.
The rule is in `crates/lw-run/src/session_choice.rs`: the same place, the same measurement settings, the same network, and a session that is not closed or is younger than 12 hours.
The restart makes a gap. In the container test of task 0597 it was about 0.05 s. On macOS and Windows it is not measured. The report shows a gap as not measured, not as a fault.
There is one exception. A release that adds or changes a measurement setting can open a new session. The release notes must then say it in the first line.

**Back to an older version.** The configuration reader refuses unknown keys. An old program does not start with a key of a newer version.
`docs/ops/release.md` has the steps. This stays a procedure for technical persons.

### 3.6 Removal, and a new installation later

The rule for all platforms: **removal keeps the recorded sessions, unless the person asks to delete them.**

| Platform | Steps | Stays on the disk | How to delete the sessions |
|---|---|---|---|
| Linux `.deb` | `sudo apt remove linkwatch` (1 command) | Sessions, configuration, token, system user. `purge` keeps only the sessions and files that the person added | Delete `/var/lib/linkwatch` |
| Linux `.rpm` | `sudo dnf remove linkwatch` (1 command) | Sessions, token, system user, changed configuration | The same |
| macOS | Open **Remove linkwatch** in Applications, answer, type the password | Sessions, configuration, token, account | The question "Delete the recordings too?"; the default is **No** |
| Windows | Settings, Apps, linkwatch, **Uninstall**, UAC | Sessions, configuration, token | A Start menu entry "Delete recordings", used before the removal |
| Raspberry Pi | Write another system on the card | Nothing | The same action. The person must save a session first |

On macOS, moving a program to the Trash does not stop the service. This is why the package installs a removal program.

**Removal, then a new installation: are the old sessions found?** Yes, on the same computer, when the person did not delete them.
The data folder has the same path. The old sessions are in the list and can be compared.
A new start continues the last session only by the rule in 3.5. After more than 12 hours, a session that was closed is not continued: a new one starts.

One trap: the owner number of the files. On Linux after `purge`, the new system user can have another number.
`check` can then say `data dir` FAIL. systemd gives the folder back at the first start (task 0597).
macOS has no such help. So the removal keeps the account, and deletes it only together with the sessions.

### 3.7 A broken installation

The person sees the text on the page, or in the start window when the page does not open.

| Fault | Today (Linux) | Design for a person without a terminal |
|---|---|---|
| Port 8080 is in use | The service records without a page and logs an error | The start window (I1, I7, I10) asks the service first. It says "Another program uses the address of linkwatch. The measurement runs." It never opens the page of another program and never sends the sign-in code to it |
| Old version still runs | `check` and the log | The page shows the running version (I3). The start window compares it with the installed version and offers a restart |
| No permission for ping or data | `check` gives FAIL and a `fix:` line | The Start check card shows the same text for this platform (I6, I9). The installer repairs the rights of its own folders when it runs again |
| No space | Below 200 MiB of free space linkwatch drops the measurements and keeps events and speed tests. Below 20 MiB it writes nothing (`crates/lw-store/src/disk.rs:25-27`). There is an event `disk_pressure` | The installer refuses below 1 GB of free space. The page says that measurements are not saved and names the folder |
| No network | The service waits for an interface | The same. The page opens at `127.0.0.1` |
| Wrong configuration | The service does not start; the log names the line | The start window shows this line. A new installation never overwrites the file |

One repair is the same everywhere: install the same version again. It keeps the sessions and the settings.

## 4. Format, account and rights

### 4.1 Package, account, places

| | Linux and Pi | macOS | Windows |
|---|---|---|---|
| Format | `.deb`, `.rpm` | `.pkg` | `.msi` |
| Reason | They exist. The system knows how to update and remove them | It can install a service for the whole computer. Notarization accepts it [[a4]]. A disk image with an app cannot start before login without one more approval | It can make an own service account, a firewall rule and folder rights. The Store also accepts it |
| Refused | Flatpak and Snap: a sandbox that limits network and Wi-Fi access (not tested) | Homebrew as the main path: it needs a terminal | MSIX: its service can use only three shared accounts [[m4]] and needs a restricted capability. The Store in general does not allow a dependency on a service of another maker (policy 10.2.4) [[m5]]; its effect on our own service is not verified |
| Account | System user `linkwatch` | Own hidden user `_linkwatch`, `UserName` in the launchd file | Virtual account `NT SERVICE\linkwatch` |
| Program | `/usr/bin/linkwatch` | `/Library/Application Support/linkwatch/bin/`, owner root | `%ProgramFiles%\linkwatch\` |
| Configuration and token | `/etc/linkwatch/` | `/Library/Application Support/linkwatch/etc/`; the service can read, not write | `%ProgramData%\linkwatch\etc\`; rights only for administrators, the system and the service |
| Sessions | `/var/lib/linkwatch/` | `/Library/Application Support/linkwatch/data/` | `%ProgramData%\linkwatch\data\` |
| Page on other devices | On, with the token (ADR 0014) | Off at the installation: `127.0.0.1` only | Off at the installation: `127.0.0.1` only |

Reasons for three choices:

- **Own account on Windows, not `LocalService`.** Other services share `LocalService`. They could then read the token and the sessions. [platform-facts.md](platform-facts.md) WF23 speaks about `LocalService`. Test WT1 must run with the virtual account.
- **Program in a folder of root on macOS.** An administrator runs the start window. A program in a folder that a normal account can change is then a danger.
- **Page only on this computer on macOS and Windows.** A laptop moves to foreign networks. A Linux box or a Pi stays at home. ADR 0014 was written for Linux; this is a new default and needs one line in an ADR.

### 4.2 Rights for each kind of data

| Data | Linux | macOS | Windows | Without the right |
|---|---|---|---|---|
| Ping on one interface | The package sets `ping_group_range`; no root | No root (MF1, MF2) | No administrator (WF7). Whole milliseconds only (WF8) | No measurement: `check` gives FAIL |
| Signal, rate, channel | No right | No right (MF31) | No right (WF1) | – |
| Wi-Fi name and access point | No right | Location. If a service can get it: unknown (MF33) | Location, since the release of autumn 2024 [[m6]]. If a service can get it: unknown (WF5) | Names are "not permitted". A change of the access point is not proved |
| List of neighbour networks | `CAP_NET_ADMIN` for an active scan, in the service file | Not planned | Location [[m6]] | Only older results on Linux; none on Windows |
| Devices in the home network | Own yes for each network (ADR 0026) | No list (ADR 0026) | Later | No history of devices |
| Packet and error counters of the interface | No right | No right for our program (MF10) | No right | – |
| TCP counters of the whole computer | No right | root (MF16) | No right | On macOS "not permitted": we do not run as root for it |
| MAC address of the router | No right | A placeholder (MF19) | No right | Proof of "the same network" is weaker (0761) |
| System journal | Level `diagnose`, off by default | Not planned | Not planned | Kernel facts are unknown |

The Windows rows are from documents. No row was tested under a Windows service. The macOS rows were tested from a shell, not under `launchd` (test MT5).
Windows shows its location question only to a program of the signed-in person, not to a service [[m6]].

### 4.3 Boot, login, sleep

| | Linux and Pi | macOS | Windows |
|---|---|---|---|
| Start at boot, before login | Yes, systemd | Yes, a daemon. With disk encryption, before the first unlock: not verified | Yes, automatic service |
| After sleep | The same session continues; the time is a gap | Task 0678 | Task 0680 |
| Keeps the computer awake | No | No | No |

linkwatch does not stop the sleep of a laptop. The installer and the Start check say: connect the power and turn sleep off for the test.
The launchd file needs a `ProcessType`. Without it macOS can move timers (MF38), and the tick is each second.

### 4.4 Firewall question

- **Probes go out.** No platform asks for this.
- **Linux.** The package does not change the firewall. With `firewalld`, another device needs an open port (`docs/INSTALL.md`, step 3).
- **macOS.** The firewall can ask when another device connects to a program that is not in its list. It refuses until the person answers [[a3]]. With the page on `127.0.0.1` this question does not come. When it applies to a daemon without a window: not verified.
- **Windows.** Incoming traffic is blocked without a rule. A person who is not an administrator gets a block rule with any answer to the question [[m7]]. So the installer makes the rule and avoids the question. It makes it only when the person selects "Let my other devices open the page". The rule is for private networks and the local subnet.

## 5. Signatures

| | macOS | Windows | Linux |
|---|---|---|---|
| What | Developer ID Application, Developer ID Installer, notarization | Code signature of the `.exe` and the `.msi` | Checksums today; proof of origin (attestation) |
| Price for one year | **99 USD** [[a5]]. No separate price for notarization was found | OV certificate: **150 to 300 USD**. Azure Artifact Signing: about 10 USD per month. Store with MSIX: 0. EV: 400 USD or more, and no immediate trust since 2024 [[m1]] | **0** for a public repository [[g1]] |
| Limits | An individual needs the legal name, two-factor authentication and an own payment card [[a5]] | Artifact Signing for an individual: only USA and Canada; organizations: more countries [[m3]] | – |
| Not possible for us | – | SignPath Foundation: only an OSI-approved licence [[s1]]. Our licence is PolyForm Shield | Debian main has the same type of rule (our reading) |
| Without it a person sees | Refusal, then the path of 3.2 | SmartScreen with an unknown publisher, or a full block | Nothing on `.deb`. `dnf` says that it skipped the check |

**What the owner does by hand.**

- Apple: enrol, pay, accept the agreement, make both certificates, make a key for notarization. Renew each year. The role "Account Holder" makes the certificates [[a6]].
- Windows: prove the identity to the certificate maker, receive the hardware token, sign each release with it.
- Both: accept that the certificate can show the legal name to each person who installs linkwatch.

**When a certificate ends.** An app that is signed with Developer ID still runs. An installer package opens only while its Installer certificate is valid [[a6]]. So old `.pkg` files stop at that date.

**Where a key may live.**

1. Not in the repository, a log, a task, a session or a chat.
2. First choice: in the keychain of the owner (Apple) and on the hardware token (Windows). The owner signs the file that CI built. The rule for OV keys demands such hardware [[m1]].
3. Second choice, when releases are frequent: a protected GitHub environment. It runs only for a `v*` tag and only after the owner approves the run.
4. No agent makes, reads, exports or moves a key. Microsoft gives the same advice about AI agents [[m1]].

**Linux.** The checksum file is on the same page as the package. It finds a damaged download, not a changed release.
`gh attestation verify` proves which workflow built the file [[g2]]. It needs no key of ours. A normal person does not run it; it is for technical persons and distributors.
Signed package repositories (`apt`, `dnf`) need a long-lived key and a server. We do not make them now: see section 7.

## 6. Raspberry Pi

### 6.1 Image, package or container

| Way | For | Against |
|---|---|---|
| **Image** (D4 b) | No terminal. The program and the page name are ready | We must build and test it for each release. It is about as large as Raspberry Pi OS Lite: a download of 0.56 GB, 3.1 GB on the card [[r2]] |
| **Package on Raspberry Pi OS** | Exists today. The system stays under the control of the person | SSH and commands |
| **Container** | – | A terminal and a container program. It needs the host network. The container tests did not show Wi-Fi. Refused as a product path |

The image is the official Raspberry Pi OS Lite, 64-bit, plus our `.deb` and one small first-start step. We do not build an own system.
Reason: Imager settings and system updates stay those of Raspberry Pi. `rpi-image-gen` is the other way; it has native support only on Debian arm64 [[r3]].
The rules for a changed image with the Raspberry Pi name: not verified. The owner must know them before publication.

### 6.2 Models

| Model | 64-bit [[r2]] | Decision |
|---|---|---|
| Pi 5, Pi 4 | Yes | **Recommended.** Cable and Wi-Fi in one board, and the most reserve |
| Pi 3 B, 3 B+ | Yes | Possible. The load is not measured |
| Pi 3 A+, Zero 2 W | Yes | Only one path, because the board has no network socket. linkwatch then cannot separate Wi-Fi from the line |
| Pi 2, Pi 1, Zero, Zero W | Not in the list of Imager | Not supported |

The 64-bit column is from the list of Imager. The sockets and memory of the boards were not read in a primary source.
No model has a number for CPU load, memory or temperature with linkwatch. "Recommended" can change after I12.

### 6.3 How the person finds it

1. `http://<name>.local:8080/`. Raspberry Pi OS tells its name to the network by mDNS (second-hand: search text of the official documentation [[r4]]).
2. If the phone does not find the name: the device list of the router shows the name and address.
3. If both fail: connect the cable. Then try 1 and 2 again.

Two Pis need two names. The image has no fixed name that is stronger than the name from Imager.
The open port exists only with a token file. If `linkwatch-password.txt` is empty, linkwatch measures. The page says how to set the password and shows no data.

First-start step, rules for I14:

- Read the file one time, write the token file with the mode of today, then delete the text file.
- Refuse a password that is too short or has a character that is not permitted. Write the reason into a new text file on the card, without the password.
- Never print the password or write it into a log.
- A deleted file can leave traces on a card. The download page says so.

### 6.4 Writes to the card

- linkwatch forces the data to the card every 5 s by default (`crates/lw-model/src/storage_cfg.rs`).
- A synthetic day of two paths with all streams is 120.6 MB before compression (ROADMAP §9). It is about 3.6 GB in 30 days.
- The package keeps at most 30 days and 1 GiB. It drops measurements below 200 MiB of free space.
- The real writes are more, because the file system and the compression add their own. **Card wear is not measured.**
- Use a card of 16 GB or more. A longer force interval saves writes but loses more seconds after a power cut. Change it only after a measurement (I12).

### 6.5 Clock

A Pi 5 has a clock chip, but it needs a battery to keep the time without power. The older models set the time from the network (second-hand [[r5]]).
systemd stores the last known time in a file and starts from it. So the clock does not go back before that time [[l1]]. It can be hours or months wrong.

- Durations and the one-second tick use a clock that does not jump. They stay correct.
- When the real time arrives, linkwatch writes an event for the jump. Times before it stay wrong. The session name keeps the wrong date.
- linkwatch deletes nothing by age before the clock is synchronized. The size limit still works.
- A sign-in has no end date until then (`docs/LIMITS.md`).

### 6.6 The Pi has no internet at the first start

1. The image holds everything. The first start downloads nothing.
2. linkwatch measures the router and says that the internet does not answer. This is a correct result, not a broken installation.
3. The page works in the home network.
4. The clock is wrong until the internet comes. See 6.5. The page already has an advice "Observer clock is not synchronised". I14 checks that it appears here.
5. No network at all, for example a wrong Wi-Fi password: linkwatch waits. The person connects a cable, or writes the card again.

One test is necessary. The service starts after `time-sync.target` (`deploy/linkwatch.service:5`). If an image turns on `systemd-time-wait-sync`, this target waits for the internet [[l1]], and linkwatch does not start. I13 must prove that the image does not do this.

## 7. Updates

| Question | Answer (D3 b) |
|---|---|
| Who checks? | The person |
| How often? | When they want. The page shows the version and its date. After 180 days it says "This version is old". The number comes from the local clock and the build date |
| What is sent out? | linkwatch sends nothing. The link opens the release page in the browser. The site then sees the browser, as for each visit |
| Who installs? | Only the person, with the installer and the password |
| Failed update | The old sessions stay. Install the older file by the procedure in 3.5 |

**Comparison with the product rules.** README, `docs/INSTALL.md` ("Follow releases") and [EVIDENCE-AND-CANARY.md](EVIDENCE-AND-CANARY.md) say that linkwatch does not check for new versions over the network. No ADR has this rule. D3 b keeps it.
ADR 0014 says that an update never opens the page to the network. The installers for macOS and Windows keep this rule.

**Option c, if the owner wants it.** One request per day to the release page, off by default. It sends the public address of the home and the time. It needs an ADR and a change of the README.

**No package repository now.** With one, the system looks for updates, and some systems install them alone. This is against "nothing is installed without the person". It also needs a signing key for years.

**Raspberry Pi.** The image leaves the update settings of Raspberry Pi OS as they are. An old Pi without system updates is a risk in the home network. The download page says how to update.

## 8. Order of work

The names I1 to I14 are not task ids. Each one is at most one agent and one branch.
Task files: I1 0790, I2 0791, I3 0792, I4 0793, I5 0794, I8 0795, I9 0796, I11 0797, I14 0798.
"Paid" is a paid account. "Device" is a computer that we do not have or a real person at a screen.

| # | Work | Depends | Paid | Device | Changes |
|---|---|---|---|---|---|
| I1 | Linux: the menu entry **linkwatch** asks for the password, starts the service and opens the page signed in | 0758, D2 | No | Person at a Linux desktop | New |
| I2 | Release: attestation for each file; the packaged program runs once | 0765; owner yes for the workflow file | No | No | New |
| I3 | The page shows version, date and the link to releases | D3; UI work is last | No | No | New |
| I4 | macOS: folders, account, rights of the token file | 0678 | No | No; the Mac is there | New, before 0410 |
| I5 | `web open` on macOS: prove which program holds the port without the Linux tables. The code does not appear in a list of processes | I4 | No | No | New, before 0410 |
| I6 | `check` on macOS, with texts for this platform | 0679 | No | No | **0409**, macOS half |
| I7 | macOS `.pkg` without a signature: launchd file, start window, removal program, installation test in CI | I4, I5, I6 | No | Person at a Mac | **0410**, part 1 |
| I8 | macOS: sign, notarize, publish | I7, D1 | **Apple** | A Mac with no developer tools | **0410**, part 2 |
| I9 | `check` on Windows; folders, rights of the token file, `web open` | 0681 | No | **Windows computer** | **0409**, Windows half |
| I10 | Windows `.msi` without a signature: service, account, firewall choice, removal, installation test in CI | I9 | No | **Windows computer** | **0411**, part 1 |
| I11 | Windows: sign and publish | I10, D1 | **OV certificate** | Hardware token; Windows 11 with Smart App Control | **0411**, part 2 |
| I12 | The arm64 `.deb` on a real Pi: start, load, writes, 7 days | – | No | **Raspberry Pi** | Part of 0601 |
| I13 | Pi image from the release `.deb`; test Imager settings and the time target; boot in an emulator | D4, I2 | No | No for the build; a card writer for Imager | **0430**, part 1 |
| I14 | First start: password file, texts, guide; first boot on a real Pi | I13, D5, I12 | No | **Raspberry Pi** | **0430**, part 2 |

Order: I1, I2 and I12 first, because they help the platform that works today. Then I13 and I14. I4 to I7 follow the Mac observer. I9 to I11 wait for a Windows computer.
I1, I3, I4 to I7 and I13 to I14 are product work: one worker, in the order of HANDOFF.md section 3.

If I9 is too large for one branch, split it into `check` and the rights of the files.
The `.msi` tool WiX asks for a fee only from users with revenue of 10 000 USD or more from work with it [[m8]]. We read this as no fee for us today.

## 9. Proof

| Installation | CI can prove | Only a person with a real computer can prove |
|---|---|---|
| Linux `.deb`, `.rpm` | Install, start, first tick, update during a session, remove, purge, install again. Containers do this today (0597). GitHub has arm64 Linux runners [[g3]], so the arm64 program can run on a real arm64 CPU | Menu entry and password window, double click, `firewalld`, SELinux, a phone as the second device |
| macOS | Runners exist and allow `sudo` without a password [[g3]]: install the `.pkg` by command, first tick, account and rights, update, remove, install again. After I8: check of the signature and of the notarization | Gatekeeper with a file from a browser, text of the notices, an account that is not an administrator, Wi-Fi, sleep, start before login |
| Windows | Runners exist: silent install of the `.msi`, first tick, folder rights, firewall rule, update, remove. UAC is off there [[g3]], so CI does not test the question | SmartScreen, Smart App Control, UAC, a standard account, Wi-Fi, sleep, a second device |
| Raspberry Pi | Build of the image; boot in an emulator; `linkwatch check` gives no FAIL; start with no internet; password file is used and deleted | Imager settings, real Wi-Fi, `.local` name on phones, first-boot time, clock without battery, load, card wear, power cut |

One test is the same for each package in CI. It starts a session, installs the next version, and expects the **same** session and one gap. Then it removes and installs again, and expects the old session in the list.

One test needs a person who does not know the project. They get only the download page. We count clicks, commands, prompts and questions. The targets of section 3 are true only after this test.

## 10. A second account on the same computer

A second person signs in to the computer with their own account and opens `http://127.0.0.1:8080/`.

1. The page shows the sign-in page and a code. It shows no data. An address of this computer gives no rights (ADR 0021).
2. The first person opens the page **Access** in their browser and allows the code. No command is necessary.
3. The second person cannot do this alone. An administrator can: the start window asks for their password.

The browsers of two accounts do not share the sign-in. The files are also closed: only the service and administrators read the sessions and the token.
Windows does not have this file protection today. So I9 must come before each Windows package.
The known limit stays: a sign-in at `127.0.0.1` goes to each port of this address (`docs/LIMITS.md`). A second account that runs a web program there is a risk. The guide says so.

## 11. Contradictions between documents

| # | One text | Other text | This document |
|---|---|---|---|
| 1 | Task 0430: a setup access point or a web form for the Wi-Fi password | EVIDENCE-AND-CANARY §3.1 and INSTALL: linkwatch never asks for a Wi-Fi password | D4 asks the owner |
| 2 | The brief: a person without a terminal | Owner 2026-12-08: the technical home user first; `postinst:59`: the administrator reads the configuration before the start | D2 asks the owner |
| 3 | Task 0409 depends on 0679 **and** 0681 | 0681 is blocked | Split: I6 and I9 |
| 4 | platform-maximum §4.4: the daemon needs no signature | platform-facts MF37: a download needs it | Both are true. A download needs it |
| 5 | ROADMAP and AGENTS: arm64 and Raspberry Pi OS as a normal target; INSTALL: "Raspberry Pi OS are tested" | No record of a start on a real Pi | "Never started" is used. I12 proves it, or INSTALL must change |
| 6 | DEPLOYMENT-SCENARIOS D1a: stop when the port is in use | The service records without the page | The service of today is better: no data is lost |
| 7 | ADR 0014: the page is open to the home network with a token | Section 4.1: closed on macOS and Windows | A new default; needs a line in an ADR |
| 8 | platform-facts WF23: `LocalService` | Section 4.1: own virtual account | WT1 tests the own account |
| 9 | Microsoft gives two lists of countries for Artifact Signing [[m1]] [[m3]] | – | Both limit an individual to USA and Canada |

## 12. Not verified

- The text and effect of the macOS notice about background items, and the exact clicks of the macOS installer.
- If files from a `.pkg` get the quarantine attribute. macOS 27 does not load such a launchd file (MF37). I7 must test it.
- If a service gets the location permission on macOS or Windows.
- If the virtual account can do all probes on Windows (WT1), and if launchd with `UserName` can (MT5).
- If `winget` accepts an installer without a signature.
- If Imager offers its settings for our image, and the rules for the Raspberry Pi name.
- If Ubuntu 26.04 and Raspberry Pi OS install a `.deb` with a double click.
- The real price of an OV certificate from one named seller. The range is from Microsoft.

## 13. Sources

All read on 2026-12-23.

- [a1] Apple, Safely open apps on your Mac: https://support.apple.com/en-us/102445
- [a2] Apple, Open a Mac app from an unknown developer: https://support.apple.com/guide/mac-help/mh40616/mac
- [a3] Apple, Block connections to your Mac with a firewall: https://support.apple.com/guide/mac-help/block-connections-to-your-mac-with-a-firewall-mh34041/mac
- [a4] Apple, Notarizing macOS software before distribution: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
- [a5] Apple, Become a member, and Program enrollment: https://developer.apple.com/programs/enroll/ and https://developer.apple.com/help/account/membership/program-enrollment/
- [a6] Apple, Developer ID certificates: https://developer.apple.com/support/developer-id/
- [m1] Microsoft, Code signing options: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
- [m2] Microsoft, SmartScreen reputation: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation
- [m3] Microsoft, Artifact Signing quickstart: https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
- [m4] Microsoft, desktop6:Service: https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-service
- [m5] Microsoft Store Policies 7.20: https://learn.microsoft.com/en-us/windows/apps/publish/store-policies
- [m6] Microsoft, Wi-Fi access and location: https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes
- [m7] Microsoft, Windows Firewall rules: https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules
- [m8] WiX, maintenance fee agreement: https://github.com/wixtoolset/wix/blob/main/OSMFEULA.txt
- [s1] SignPath Foundation, conditions: https://signpath.org/terms.html
- [g1] GitHub, Using artifact attestations: https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations
- [g2] GitHub, Artifact attestations: https://docs.github.com/en/actions/concepts/security/artifact-attestations
- [g3] GitHub, GitHub-hosted runners: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- [r1] Raspberry Pi Imager, README: https://github.com/raspberrypi/rpi-imager
- [r2] Raspberry Pi Imager, list of systems and models: https://downloads.raspberrypi.com/os_list_imagingutility_v4.json
- [r3] rpi-image-gen, README: https://github.com/raspberrypi/rpi-image-gen
- [r4] Raspberry Pi, Getting started (search text only; the page refuses automatic reading): https://www.raspberrypi.com/documentation/computers/getting-started.html
- [r5] Raspberry Pi, computer hardware, and forum (search text only): https://www.raspberrypi.com/documentation/computers/raspberry-pi.html
- [l1] systemd-timesyncd.service: https://www.freedesktop.org/software/systemd/man/latest/systemd-timesyncd.service.html
- [u1] Ubuntu Discourse, GUI deb package installs, 2024: https://discourse.ubuntu.com/t/supporting-gui-deb-package-installs-in-noble/43156

[a1]: https://support.apple.com/en-us/102445
[a2]: https://support.apple.com/guide/mac-help/mh40616/mac
[a3]: https://support.apple.com/guide/mac-help/block-connections-to-your-mac-with-a-firewall-mh34041/mac
[a4]: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
[a5]: https://developer.apple.com/programs/enroll/
[a6]: https://developer.apple.com/support/developer-id/
[m1]: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
[m2]: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation
[m3]: https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
[m4]: https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-service
[m5]: https://learn.microsoft.com/en-us/windows/apps/publish/store-policies
[m6]: https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes
[m7]: https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules
[m8]: https://github.com/wixtoolset/wix/blob/main/OSMFEULA.txt
[s1]: https://signpath.org/terms.html
[g1]: https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations
[g2]: https://docs.github.com/en/actions/concepts/security/artifact-attestations
[g3]: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
[r1]: https://github.com/raspberrypi/rpi-imager
[r2]: https://downloads.raspberrypi.com/os_list_imagingutility_v4.json
[r3]: https://github.com/raspberrypi/rpi-image-gen
[r4]: https://www.raspberrypi.com/documentation/computers/getting-started.html
[r5]: https://www.raspberrypi.com/documentation/computers/raspberry-pi.html
[l1]: https://www.freedesktop.org/software/systemd/man/latest/systemd-timesyncd.service.html
[u1]: https://discourse.ubuntu.com/t/supporting-gui-deb-package-installs-in-noble/43156
