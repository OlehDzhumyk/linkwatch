# History of the devices in a network (spec for task 0690)

Status: accepted by the owner, 2026-12-22: D1 a, D2 a, D3 a, and the store format (ADR 0026). Code: tasks 0691 to 0697, not started.
Code facts: master `0c602051`. ADR draft: [0026](../adr/0026-device-history-in-one-file-after-a-yes-for-each-network.md).
Builds on [home-mode.md](home-mode.md) (§6, rows H1-H8), [ADR 0013](../adr/0013-continuous-mode-retention-and-daily-summaries.md) and [ADR 0018](../adr/0018-evidence-bundle.md).
All addresses, MACs and names below are invented.

Owner, 2026-12-22:

1. The raw values (IP, MAC, name) may be stored as a history, with a warning. Delete, automatic delete and masking are options.
2. The history is possible in each network. A network that is not the home has a stronger warning. Its text recommends masking and a short automatic delete period.
3. The yes is for one network. In a network that is not the home, the yes permits only the **passive list**. The **active sweep** is a separate switch, off by default.

## 1. Result in short

1. One file holds everything: `<data_dir>/device-history.json`, mode 0600. No session file, event, log or answer for a guest gets a raw value. One delete removes them all.
2. Nothing is stored without a yes. A person on the measuring computer gives it, for one network, after the warning. No key of the config file gives it.
3. Before the yes, and in a network that is not known, linkwatch keeps counts only, as today.
4. At home the yes also starts the sweep of today: one echo to each address, each 15 min. In another network linkwatch only reads the table that the kernel has already: no packet.
5. Only a browser with a `host` or `full` key, and a command of root, can read the list. "Full access for everyone" does not include it.
6. Size: about 4 KB more per day for 30 devices, about 0.4 MB after 90 days.
7. No new verdict, finding, headline or alert. No golden file changes. An older linkwatch ignores the file.

## 2. Terms

- **device**: one MAC address in one network. A person can have more than one (§9).
- **home**: `HomeView::path_state` of the path says `Home`. **Other network**: `Off`, `Away` or `RouterChanged`, with a router MAC that is known. **Not known**: `Unknown`, or §3.2.
- **passive list**: the neighbour table of the kernel, read without a packet. **Sweep**: one ICMP echo to each address of the subnet (`lw-sense` `lan.rs`), then the same table.
- **raw values**: IP address, MAC address, name from the network, and the label that a person gives.
- **sighting**: one device in one read. **Span**: a time from the first to the last sighting without a long pause.

## 3. The network and the yes

### 3.1 State table

| Network now | A yes for it | Passive list | Sweep |
|---|---|---|---|
| Home | no | counts only | as today: only with `lan_s > 0`, counts only |
| Home | yes | stored | on, unless the person turned it off; period `lan_s`, or 900 s when `lan_s = 0` |
| Other, home mode off | no | counts only | as today: only with `lan_s > 0`, counts only |
| Other, home mode on | no | counts only | **none**, also with `lan_s > 0` (new, see below) |
| Other | yes | stored | off, unless its own switch is on. `lan_s` does not turn it on |
| Not known | not possible | counts only | as today: only with `lan_s > 0`, counts only |

"Counts only" means the present `LanSample`: numbers, no value of a device. With `lan_s = 0` (the default) and no yes there is no count, as today.

**New for `lan_s > 0`:** with home mode on, linkwatch knows that a network is not the home. Then it sends no sweep without the switch of that network.
Reason: the owner made the sweep of another network a separate choice. The price: a person with home mode on and `lan_s > 0` has no counts there.
With home mode off, or with an unknown network, nothing changes for present users.

### 3.2 Which network is it?

- The identity of a network is the router MAC. For another network it is the router MAC **and** the IPv4 subnet.
- A name of a Wi-Fi alone never proves a network. On Wi-Fi the name must also be one of the names that the network had at the yes; else linkwatch asks again.
- At the yes, linkwatch takes all paths of now with this router. So one yes is for the cable and the Wi-Fi of one router.
- A yes for the home counts only while `path_state` is `Home`. Home mode off = the recording waits, and the status says why.
- **No yes is possible** (state "not known") when: the facts are older than 15 s; the router MAC is missing or a placeholder (macOS); the neighbour entry of the router is permanent; the path is not a cable or a Wi-Fi;
  or the router MAC is a VRRP address (`00:00:5e:00:01:xx`, `00:00:5e:00:02:xx` [S1]). Many sites have the same VRRP address, so it proves no network. Such networks (offices, universities) keep counts only.
- A copy of a network with the same router MAC, the same name and the same subnet looks like that network. linkwatch cannot see the difference, as in home mode (LIMITS row).

### 3.3 When the yes is asked

| Case | What happens |
|---|---|
| Home mode is turned on, or a new router is confirmed | The page and `linkwatch web home on` name this option after the home question. It is a second question with its own answer |
| Another network, and the history is on in at least one network | The page asks one time for this network. A "no" is remembered as a hash, so it does not ask again |
| Another network, never used | No question. The status and the settings page show the option |
| Service without a screen | The way to say yes is `sudo linkwatch devices on` (§8.3), also over SSH. The service never asks and never starts alone. The journal has one INFO line per network, without a value: "device history: no answer for this network; see `sudo linkwatch devices`" |

Only a host request gives the yes, as for "home mode on" (state table 5 of `caller.rs`): a browser with a `host` key, or root with the command. A `full` key gets 403.

- The page or command sends back `seen`: SHA-256 of the identity of the network, home or other, the options and the version of the warning. When one of them changed, the answer is 409 and nothing is stored.
- The yes is stored with its day and the version of the warning. When a later linkwatch stores more kinds of values, the version grows and the old yes does not cover them.

### 3.4 Passive list or sweep in another network

| | Passive list | Sweep |
|---|---|---|
| Packets | 0 | 253 echoes in a /24 per round, and up to 3 ARP requests for each address without a device [S2]: about 700 broadcasts |
| Who can notice | nobody | the network: guard systems can take it for a scan and block this computer |
| What it finds | devices that talked to this computer: the router, a DNS server, a printer, a device that looked for this computer. With client isolation often the router only | each device that answers ARP, also one that drops ping |
| Rules and law | this computer has the values already; storing them can still need a reason | many network rules forbid it |
| Permitted by the yes | **yes** | **no**: a separate switch with its own warning line |

Decided by the owner. The reason: the passive list adds no traffic and asks nobody. Whether a law permits the list was **not checked**; it depends on the country and on the purpose. So the warning says "can forbid".

### 3.5 Changes while it runs

1. **A sighting waits 90 s in memory** before it goes into the list (`HOLD_S`). It is dropped when the network, the yes or the generation changed in that time.
   Reason: after a move the kernel can keep the old router MAC for about 1 minute (LIMITS, home mode). Without the wait, devices of a café could go into the home list.
2. A generation number changes with each yes, off, mask, delete and settings change. After "delete all" it goes on in memory; a new file starts with a random one, so a page never takes an old list for the present one. A read or a sweep takes the number at its start. Another number at its end = the result is dropped.
3. The sweep looks at the network and the generation before each group of 32 echoes. When they changed, it stops. So "off" ends the packets within about 1 s.
4. The first passive read after a sweep of counts comes at least 60 s after it. The entries of that sweep are then old (45 s at most [S2]) and do not count.

## 4. Values and sources

No source needs a new permission. Linux: the service keeps `CAP_NET_ADMIN` only.

| Value | Source on Linux | Packets | macOS | Notes |
|---|---|---|---|---|
| MAC | neighbour table, `RTM_GETNEIGH` over netlink (`rtnl_events` reads it already) | 0 | missing: `permission` | a private (random) address is marked: bit 0x02 of the first byte |
| IPv4 | the same | 0 | with a sweep only, but no yes is possible | at most 8 per device, the oldest goes |
| IPv6 | the same, in the same read | 0 | missing | in the same limit of 8. No IPv6 sweep: the range is too large |
| Name from the network | reverse DNS question to a DNS server in the subnet (§4.2) | 1 question per device and day | missing | home only. Decision D2 |
| Label | a person types it | 0 | – | the best name: it needs no source and is always right |
| Maker | first 3 bytes of the MAC in the list of systemd, `/usr/lib/udev/hwdb.d/20-OUI.hwdb` (§4.3) | 0 | missing | none for a private MAC |
| First seen, last seen | the clock at the sighting | 0 | – | |
| Present or absent | spans (§4.1) | 0 | – | "seen now" or "not seen since". Never "left" and never "off" |
| Medium of the device (cable or Wi-Fi) | **none without a login to the router** | – | none | stored as missing. The list has only the path of this computer that saw it (`on`: `ethernet`, `wifi`) |
| Answer time | the echo of the sweep. Today the value is dropped (`lan.rs:63-67`) | 0 more | with a sweep | last, lowest, highest. Missing without a sweep, or when the device drops ping |

**macOS:** a normal program gets the placeholder `02:00:00:00:00:00` for the router, and an empty neighbour table ([platform-maximum.md](platform-maximum.md) §4.2). So the network is "not known", no yes is possible, and a Mac stores no value of a device (today it has no count either).
The status says "not available on this Mac: the system does not show the MAC address of the router". The placeholder is never stored. **Windows: later.**

### 4.1 What is a sighting

| Read | A device was seen when |
|---|---|
| Passive, each 60 s | its entry is `REACHABLE`; or its entry is complete and was not in the read before. An ARP request of another device makes a new `STALE` entry [S3], so a new one is a sign of life |
| The first passive read after a start or a change of network | its entry is `REACHABLE`. Old entries prove nothing: the kernel keeps up to 128 of them without a time limit [S2] |
| Sweep | its echo came back; or, 10 s after the last echo, its entry is `REACHABLE` |

Why 10 s: the kernel waits 5 s before it tests an old entry, then asks up to 3 times with 1 s between [S2]. A read directly after the sweep still shows a device that left. The present count (`arp_alive`) has this fault of one round; this task does not change it.

- A span ends when a device was not seen for 45 min, or for 3 periods of the sweep when that is longer (`QUIET`). Reason: phones sleep and miss single rounds.
- In the passive list "not seen" means only "did not talk to this computer". The page and the command say this above the list.
- The own addresses and MACs of this computer are not in the list.

### 4.2 Name from the network

1. Only in the home network. In another network linkwatch asks for no name: the warning there promises no extra packet, and the sweep line names only the echoes.
2. One PTR question per device and day, for its private IPv4 address. At most 1 question per second and 64 per day. Timeout 900 ms, no second try.
3. The question goes only to a DNS server **inside the subnet** (nearly always the router). No such server = no name. A public DNS server never gets the address of a device. A router should answer these questions itself [S4]; a router that sends them on tells its provider a private address, but no name.
4. The answer is untrusted text. `clean_name` keeps the first label, at most 63 characters, only `A-Z a-z 0-9 - _`. Each other character becomes `?`. A name without a letter or digit is dropped. So control characters, HTML, quotes and text that changes its direction cannot be stored.
5. A name proves nothing: each device chooses its own. The list says "name from the network" and shows the label first.

Later, not in these tasks: mDNS (needs the port 5353 that other programs share, and a group membership on the network); UPnP, NetBIOS; the device list of the router (needs a login; it is the only source of the medium).

### 4.3 Maker

- linkwatch adds no list of its own: the licence for passing on the IEEE list was **not found**. It reads the file of the installed systemd (3.2 MB on the main branch) line by line, only when a new MAC that is not private comes. No file = maker missing.
- That each distribution has this file: **not checked**; task 0695 looks on the lab host.
- The text of the file goes through the same cleaning, but keeps spaces, `.`, `,` and `&`.

## 5. The warning

The day period and the packet lines change with the options, also when D2 or D3 gets another answer. In the page "No" has the focus. In the command the person types `yes`.

### 5.1 Home network

> **Keep a list of the devices in your home network?**
> linkwatch will store the IP address, the MAC address and the name of each device, and the times when it was seen. **This list shows who is at home, and when.** Tell the people who live with you, and your guests.
>
> - Only this computer and browsers that are signed in with full access can read the list. Other devices cannot.
> - To find the devices, linkwatch sends one small packet to each address of your network every 15 minutes. It also asks your router for the name of each device once a day.
> - The list stays on this computer. A device goes from the list 90 days after it was last seen.
> - You can hide the values, delete one device or delete the whole list at any time.
>
> [No] [Yes, keep the list]

> **Вести список пристроїв вашої домашньої мережі?**
> linkwatch зберігатиме IP-адресу, MAC-адресу й назву кожного пристрою, а також час, коли пристрій було видно. **З цього списку можна дізнатися, хто і коли буває вдома.** Попередьте тих, хто живе з вами, і своїх гостей.
>
> - Список видно лише на цьому комп'ютері та в браузерах, у яких виконано вхід із повним доступом. Інші пристрої його не бачать.
> - Щоб знайти пристрої, linkwatch кожні 15 хвилин надсилає по одному малому пакету на кожну адресу вашої мережі. Раз на добу він також запитує в роутера назву кожного пристрою.
> - Список зберігається на цьому комп'ютері. Пристрій зникає зі списку через 90 днів після того, як його бачили востаннє.
> - Ви можете будь-коли приховати ці дані, видалити один пристрій або весь список.
>
> [Ні] [Так, вести список]

### 5.2 Another network (public, work, guest)

> **This is not your home network. Keep a list of the devices here?**
> The devices here belong to other people. The list shows which devices were here, and when. **The rules of this network, your employer or the law can forbid this.** If you are not sure, choose "No" or ask the owner of the network.
>
> - linkwatch stores only the devices that this computer sees anyway. It sends no extra packets. Often this is only the router.
> - ☐ **Also search for devices.** linkwatch then sends one small packet to each address of this network every 15 minutes. The network can take this for an attack and block this computer. Turn this on only if the owner of the network permits it.
>
> **We recommend: hide the values, and delete each device after 7 days.** linkwatch then stores no IP address, no MAC address and no name, only the times. Both are selected already.
>
> ☑ Hide the values  ☑ Delete after 7 days
>
> [No] [Yes, for this network only]

> **Це не ваша домашня мережа. Вести список пристроїв, які тут є?**
> Ці пристрої належать іншим людям. Зі списку видно, які пристрої тут були й коли. **Це можуть забороняти правила цієї мережі, ваш роботодавець або закон.** Якщо не впевнені, виберіть «Ні» або запитайте власника мережі.
>
> - linkwatch зберігає лише ті пристрої, які цей комп'ютер і так бачить. Додаткових пакетів він не надсилає. Часто це лише роутер.
> - ☐ **Також шукати пристрої.** Тоді linkwatch кожні 15 хвилин надсилатиме по одному малому пакету на кожну адресу цієї мережі. Мережа може сприйняти це за атаку й заблокувати цей комп'ютер. Вмикайте, лише якщо власник мережі це дозволяє.
>
> **Радимо приховати дані й видаляти кожен пристрій через 7 днів.** Тоді linkwatch не зберігатиме ні IP-адрес, ні MAC-адрес, ні назв, лише час. Обидва варіанти вже вибрано.
>
> ☑ Приховати дані  ☑ Видаляти через 7 днів
>
> [Ні] [Так, лише для цієї мережі]

**Why 7 days:** a measurement of a fault runs for some days, and one full week shows a pattern of each weekday. A stay in a hotel or at a customer is mostly shorter. After it nobody needs a list of the devices of strangers.

Extra lines, before the recommendation:

| Case | English | Ukrainian |
|---|---|---|
| Home mode is off | Is this your home? Then turn on home mode first. | Це ваш дім? Тоді спершу ввімкніть домашній режим. |
| `RouterChanged` | This Wi-Fi has the name of your home network, but another router. It can be a copy of your network. If you have a new router, confirm it in home mode first. | Ця мережа Wi-Fi має таку саму назву, як ваша домашня, але інший роутер. Це може бути підробка. Якщо у вас новий роутер, спершу підтвердьте його в домашньому режимі. |
| Not known (no question) | linkwatch cannot tell which network this is, so it stores no devices. | linkwatch не може визначити, що це за мережа, тому не зберігає пристроїв. |

## 6. Delete, automatic delete, masking, off

Defaults: **home** = 90 days (D3), values not hidden, sweep on. **Another network** = 7 days, values hidden, sweep off. Each can be changed at the yes and later. The period is 1 to 3650 days, or `off`.

| Action | What it does at once | What it does not do |
|---|---|---|
| **Off** (one network or all) | No new sighting. The held ones are dropped. The list stays and automatic delete goes on | It deletes nothing |
| **Delete one device** | Its entry, label, times and addresses leave the memory and the file. The file is written before the answer | The device comes back as a new one when linkwatch sees it again. With "do not store it again" the file keeps only its hidden id |
| **Delete one network** | All its devices, its router MAC, its names and its yes | It asks again in this network |
| **Delete all** | The memory copy, the file and its temporary file: all networks, each yes and "no", the key of the hidden ids. The recording is off | See "Outside this file" |
| **Automatic delete** | A device goes when it was not seen for the period. Spans that ended before the period go too, also of a device that is still here. It works for all networks, not only for the one of now | See the clock rules |
| **Hide the values** (masking) | All raw values of the network in the file are replaced now, the old ones too. New sightings are hidden before they are stored | It cannot be undone: linkwatch does not have the old values any more |
| **Stop hiding** | From now on raw values are stored again. It needs a new yes with the warning | The old values do not come back |

If the file cannot be written (full disk, error), the command fails and says so. For a delete, linkwatch then removes the whole file when it can; if that fails too, the answer is an error: "NOT deleted". The memory copy goes in each case, and the recording is off.

### 6.1 What masking keeps

- Replaced: MAC, each IP, name, label; also the router MAC, the Wi-Fi names and the subnet of the network. The device is shown as "Device 3". A person can give a new label; the text says that a label is not hidden.
- Kept: a hidden id, "private address" yes or no, maker, times, answer times, path.
- The hidden id is the first 16 bytes of SHA-256 (`mask_key`, network, MAC). `mask_key` is 32 random bytes in the same file. The network identity and the Wi-Fi names of §3.2 are compared as hashes of the same kind.
- **Limit:** a person who can read the file can test all MAC addresses with the key and find the real one. The same limit has `addr_salt` (STORE §4). Hiding protects a screen, a screenshot and a copied list. Against root of this computer only a delete helps. The text of the command says so.
- After a month of raw data: the ids do not change, so each device keeps its times. The new file replaces the old one in one step. A crash leaves the old or the new file, never a mix; the command reports success only after the new one is on the disk.

### 6.2 Automatic delete and the clock

A device has two ages. It goes when **one** of them is over the period.

| Age | From | When it counts |
|---|---|---|
| Wall age | clock now minus last seen | only when the clock is synchronized now (`SyncCheck`) and ran synchronized for 24 h in sum since its last step of more than 1 h (constants `STEP_MIN`, `STABLE_SYNC` of the retention). The sum `steady_s` is in the file and goes on over a restart, so a laptop that runs 8 h a day has it on the third day |
| Run age | seconds that the service ran since the last sighting (`run_s` in the file, from `CLOCK_BOOTTIME`) | always |

- The run age is never more than the real age. So it cannot delete too early, also with a wrong clock.
- **The clock jumps back:** the wall age is negative and deletes nothing. The run age goes on. Entries "from the future" go by their run age. A new span starts at the step, so no span ends before it starts.
- **The clock jumps forward by a year:** 24 h of running time without a delete by wall age. When the clock is corrected in this time, nothing is lost. When not, it counts as right.
- **A computer without time synchronization:** only the run age works. Time when the service was off does not count, so a device can stay longer than the period. The status says this.
- The pass runs at the start, each hour, and before each answer with the list. So a page never shows an entry that is over its period. A pass that deletes writes the file at once.
- After a long time off, the entries go at the first pass that has a good clock. While linkwatch does not run, nothing is deleted.

### 6.3 Outside this file

"Delete all" says this before the question, and the documentation has the same text:

> This deletes the list of linkwatch on this computer. It does not delete:
> - copies that you or a program made: backups, snapshots of the disk, screenshots, saved pages;
> - the address and the MAC address of your router, and of a DNS server in your network, in the recorded sessions. linkwatch needs them for each measurement. They go with the session;
> - the list of a second computer with linkwatch. Delete it there too.
>
> On an SSD or a memory card, parts of deleted files can stay on the chips until the card uses the place again.

> Це видалить список linkwatch на цьому комп'ютері. Не буде видалено:
> - копії, які зробили ви або інша програма: резервні копії, знімки диска, знімки екрана, збережені сторінки;
> - адресу й MAC-адресу вашого роутера та DNS-сервера у вашій мережі в записаних сеансах. Вони потрібні linkwatch для кожного вимірювання й видаляються разом із сеансом;
> - список на іншому комп'ютері з linkwatch. Видаліть його й там.
>
> На SSD або карті пам'яті частини видалених файлів можуть залишатися, доки пристрій не використає це місце знову.

- **Old sessions:** they never got a value of another device. Exceptions, true today and not changed here: the router (`link.gateway`, `NetworkInfo.fingerprint`, the text of a changed router MAC), DHCP and DNS servers in the network.
- **Journal:** no level has a value of a device after task 0694. DEBUG lines of today can hold the address of a browser or of the router: found `lw-web` `serve.rs:31,36` and `token_guard.rs:151`, `lw-run` `observer.rs:93` (also in its error text), `lw-sense` `probe/mod.rs:192`. Task 0694 masks them and searches for others. Old journal files keep what they have; the systemd journal deletes them by its own rules.
- **linkwatch makes no backup** of the file and has no export of it.
- **Open pages:** each answer has `Cache-Control: no-store`. The page keeps the list only in memory, never in `localStorage`. The page that deleted shows the new list at once. Another open page asks each 30 s and when it becomes visible; it removes the old list when `gen` changed, or when it gets no good answer for 60 s.
- **Remove the program:** the packages keep the data folder. INSTALL says: run `sudo linkwatch devices delete --all` first.

## 7. The store

`<data_dir>/device-history.json`, 0600, owner = the service user. Module `lw-store` `device_history`; the raw types are private to it and to its callers `lw-run` and `lw-web`.

```json
{"v": 1, "gen": 41, "run_s": 812345, "steady_s": 86400, "mask_key": "<64 hex>",
 "networks": [{
   "id": "<32 hex>", "kind": "home", "on": true,
   "router_mac": "02:00:5e:10:00:01", "wifi_names": ["Example"], "subnet": "192.0.2.0/24",
   "yes": {"day": "2026-12-22", "warning": 1},
   "sweep": true, "mask": false, "delete_after_days": 90,
   "devices": [{
     "id": "<32 hex>", "mac": "02:00:5e:10:00:21", "private_mac": true,
     "ips": [{"ip": "192.0.2.21", "last": 1798000000}],
     "name": {"text": "tablet", "at": 1798000000}, "label": "Kitchen tablet",
     "first": 1795000000, "last": 1798000000, "last_run_s": 812300,
     "spans": [[1797990000, 1798000000]],
     "rtt_ms": {"last": 4.1, "min": 1.9, "max": 212.0}, "on_path": ["wifi"]
   }]}],
 "ignored": ["<32 hex>"], "no": ["<32 hex>"]}
```

- **Why one own file:** I1. A session is closed, compressed, bundled and copied; a value there could not be deleted by one action. **Why not the config:** an older program refuses an unknown key (`deny_unknown_fields`), and a yes must not come with a copied config.
- **Why a file and not a directory:** `sessions()` lists directories. Retention only adds the size of a file in the root to `other_bytes` and never deletes it.
- **Missing** is an absent field, never `0` or an empty text. A wrong or unknown field makes the file bad: no recording, the status says so, nothing is overwritten. "Delete all" and "on" replace a bad file. The error text has no part of the file.
- **Write:** to a temporary file in the same directory, created with 0600 (`write_atomic` of today would give 0640), then fsync, rename, fsync of the directory. A start removes an old temporary file.
- **When:** at once for each action of a person; else at most once per hour, and at a normal stop. A crash loses at most 1 h of sightings.
- **Low disk:** with `critical_free_bytes` the hourly write waits. Actions of a person still try.
- **Lock:** the service holds `flock` on `.device-history.lock` (empty) while it runs. The command `delete --all` takes it when the service is stopped.

Limits (constants with reasons in `lw-store` `limits`): 16 networks; 1024 devices in the file, 512 per network; 1000 spans per device; 100 000 spans in the file; 1024 `ignored`; 32 `no`; the file at most 4 MiB. When a limit is reached, the oldest device **without** a label goes first, then the oldest spans. The list says how many went.

### 7.1 Size and load per day

Estimates; task 0691 measures the file with `synth` data.

| | Home, 30 devices, 6 spans per device and day | Another network, passive, 5 devices |
|---|---|---|
| New data in the file | 180 spans × 24 B = **4.3 KB per day** | below 1 KB per day |
| File at the end of the period | 30 × (0.4 KB + 540 × 24 B) = **0.4 MB** (90 days) | below 10 KB (7 days) |
| Written to the disk (24 full files) | at most 10 MB per day | below 0.3 MB per day |
| Counts in the session (`Record::Lan`) | 96 lines, about 15 KB | 0 |
| Packets | 96 rounds × 253 echoes = 24 300 echoes, about 2.4 MB; about 67 000 ARP requests, about 4 MB; 30 DNS questions | **0** |

- One round of a /24 is 8 groups of at most 0.8 s: about 6.4 s. The pace of today stays: 32 echoes at the same time, 800 ms, /22 at most, no round during a speed test or a Wi-Fi scan.
- **New load:** with `lan_s = 0`, linkwatch sends no sweep today. After a yes at home it sends the numbers above. With `lan_s > 0` nothing is added but the DNS questions.
- The passive read is one netlink question to the own kernel per minute. CPU time: **not measured**.

### 7.2 Old and new versions

| Case | Result |
|---|---|
| An old linkwatch reads the folder | It ignores the file. All sessions read as before; the session format does not change (`v` stays 1) |
| Downgrade | The recording stops. **Automatic delete stops too**, because the old program does not know the file. The release notes and INSTALL say: run "delete all" before a downgrade, or delete the file |
| Upgrade again | The first pass deletes by both ages |
| `v` is newer than the program | Status "file of a newer version". No recording, no change of the file. "Delete all" works |

### 7.3 Fields that the format needs too (accepted by the owner, 2026-12-23)

Found by the brief of 0691 (2026-12-23). The rules of this document need these values, but the example above has no place for them.
They must be in `v` 1 from the first release, because an unknown field makes the file bad. No code exists, so nothing has to be converted.

| For | Field | Reason |
|---|---|---|
| "The list says how many went" (limits) | network: `"dropped": {"devices": 0, "spans": 0}` | The count must live after a restart |
| "Answers for other addresses too" (section 9) | device: `"many_ips": true`, else absent | The 9th address is not stored, so the mark cannot be calculated later |
| No automatic delete | network: `"delete_after_days": "off"`; the field is always there | An absent field must never mean "keep forever": it makes the file bad |
| A hidden network (6.1) | `router_id`, `wifi_ids`, `subnet_id` in place of `router_mac`, `wifi_names`, `subnet` | A field name says if the value is raw or a hash. Both forms together make the file bad |
| "Device 3" | device: `"n": 3`; network: `"next_n": 4` | A number is never used again, so a deleted device does not give its number to another one |
| Id of a network | `id` = 16 random bytes, made with the yes | The home list goes on under a new router. An id from the router MAC would change all device ids |
| Id of a device | as in 6.1; "network" there is this random `id` | The same id before and after "hide the values" |
| `no` | the first 16 bytes of SHA-256 (`mask_key`, the word `no`, the identity of 3.2) | A "no" has no network entry, so it cannot use the random id |
| `ignored` | moves from the top into its network; the limit of 1024 stays for the file | "Delete one network" must remove these ids too |
| A step of the clock over a restart (6.2) | top: `"clock": {"wall": 1798000000, "boot_s": 812345, "boot_id": "<hex>"}`, the last pair | With the same `boot_id`, a step is visible. With another one it is not, and `steady_s` starts again when the clock is behind `wall` |

## 8. Who can read it

| | Host request | `full` key, Bearer, old cookie | "Everyone" without a key | `view` key | Nobody |
|---|---|---|---|---|---|
| Read the list and the status | yes | yes | **403** | 403 | 401 |
| Yes, sweep on, stop hiding, longer or no automatic delete | yes | 403 | 403 | 403 | 401 |
| Off, sweep off, hide, delete, label, shorter period | yes | yes | 403 | 403 | 401 |

Rule: what makes more data needs the host; what makes less data needs full access. "Everyone" is refused because a guest or a TV in the home would see who is at home. The handler asks `caller.keyless()`, beside the guard.
A server without a token (open or locked) has no list: 403, or 401 when locked.

### 8.1 Places that never get a raw value

**By construction:** the raw types are in `lw-store`, not in `lw-model`. `lw-support-report`, `lw-notify` and `lw-core` do not depend on `lw-store`, so they cannot name them. The types have no `Serialize` for others and no `Display`; `Debug` prints counts only (as `HomeRecord`).
The list is not in `Live`, so `/api/live`, `/api/status`, the live stream and the guest view do not have it. `Record` and `EventKind` get no new value.

**One named test for each.** Each test stores the device `02:00:5e:10:00:77`, `192.0.2.77`, `canary-name-77`, `canary-label-77`, and first checks that the answer for the owner has all four. So the test cannot be green because nothing was stored.

| Place | Test | Task |
|---|---|---|
| Guest page and API (`view` key, open view, "everyone") | `a_guest_never_gets_the_device_history` | 0696 |
| Support pack, normal and strict | `the_support_pack_has_no_device_history` | 0696 |
| Evidence bundle | `an_evidence_bundle_has_no_device_history` | 0691 |
| Alerts, digest, push | `no_alert_has_a_value_of_the_device_history` | 0694 |
| Logs, each level to TRACE, with good, failed and bad-file cases | `no_log_line_has_a_value_of_the_device_history` | 0694 |
| Session files and session export | `no_session_file_has_a_value_of_the_device_history` | 0694 |
| Live snapshot and status | `the_live_answers_have_no_device_history` | 0696 |
| `Debug` and error texts | `debug_and_errors_hide_the_device_history` | 0691 |

### 8.2 API

All answers have `Cache-Control: no-store`. A `POST` follows the `Origin` rules of state table 3. A name in the page is a text node, never HTML.

- `GET /api/devices` → `{gen, state, reason, network, networks, clock}`. `state`: `on`, `off`, `no_answer`, `waits_for_home`, `not_known`, `not_available`, `bad_file`, `newer_file`. `network` = the network of now with its `seen`, `kind`, the version of the warning and the recommended options.
  Each device has `id` (8 hex digits; more when two are the same), the values of §7 and `seen_now`. A masked one has `n` in place of the values.
- `POST /api/devices/on` `{seen, sweep, mask, delete_after_days}`: the yes. 409 when `seen` is old. `{seen, no: true}` stores the "no".
- `POST /api/devices/off` `{network}` or `{all: true}`.
- `POST /api/devices/settings` `{network, sweep?, delete_after_days?}`.
- `POST /api/devices/mask` `{network}`; stop hiding = `on` with `mask: false`.
- `POST /api/devices/label` `{network, device, label}`. At most 40 characters; control and format characters give 400.
- `POST /api/devices/delete` `{device, network, ignore?}`, `{network}` or `{all: true}`. The answer comes after the write.

Texts for the page (the layout comes in the UI pass):

| Key | English | Ukrainian |
|---|---|---|
| list | Devices | Пристрої |
| seen now | seen now | зараз у мережі |
| not seen | not seen since {time} | не видно з {time} |
| passive note | Only devices that talked to this computer. A missing device can still be in the network. | Лише пристрої, які зв'язувалися з цим комп'ютером. Якщо пристрою немає у списку, він усе одно може бути в мережі. |
| private MAC | private address: the device can come back as a new one | приватна адреса: пристрій може знову з'явитися як новий |
| answers for others | answers for other addresses too | відповідає також за інші адреси |
| delete one | Delete this device? It comes back if linkwatch sees it again. | Видалити цей пристрій? Він з'явиться знову, якщо linkwatch його побачить. |
| ignore | Do not store it again | Більше не зберігати його |
| mask | Hide all addresses and names of this network? The old ones are deleted too. You cannot undo this. The times stay. | Приховати всі адреси й назви цієї мережі? Старі також буде видалено. Скасувати це неможливо. Час залишиться. |
| waits | Paused: this is not your home network now. | Призупинено: зараз це не ваша домашня мережа. |

### 8.3 Command

It follows `linkwatch web home`: HTTP to the own service with the owner token, the check of the socket owner, and text from the network through `printed`. English only, as all commands. Linux only, except `delete --all` with a stopped service.

```
sudo linkwatch devices                       the state, this network, the options
sudo linkwatch devices list [--network <id>] [--json]
sudo linkwatch devices on [--sweep on|off] [--mask on|off] [--delete-after <days>|off] [--network <id> --yes]
sudo linkwatch devices off [--network <id>]
sudo linkwatch devices label <device> <text>
sudo linkwatch devices mask [--network <id>] [--yes]
sudo linkwatch devices delete <device> [--ignore] | --network <id> | --all  [--yes]
```

- `on` prints the warning of §5 for this network with its options and asks for `yes`. Without a terminal it needs `--yes` **and** `--network <id>`; the id comes from `linkwatch devices`. So a script cannot say yes to a network that nobody looked at. Another network now = exit code 1, nothing stored.
- `mask` and `delete --all` print the text of §6.3 or of the table above and ask for `yes`.
- `delete --all` also works when the service is stopped: root takes the lock and removes the file and the temporary file. When the service holds the lock but does not answer, the command changes nothing and says so.
- **With `[web] enabled = false`** the command cannot reach the service, as `linkwatch web home` today. Then no yes is possible, and a list from before waits (automatic delete goes on). The command says so, and that `[web] listen = "127.0.0.1:8080"` is enough. `delete --all` works after the service is stopped.
- `--json` has raw values. The help text says that the output shows who is at home.

Example (home, not hidden):

```
Home network, on since 2026-12-22. 3 devices, 2 seen now. Entries go after 90 days.
ID        LABEL           NAME      IP           MAC                LAST SEEN
3f9a12c0  Kitchen tablet  tablet    192.0.2.21   02:00:5e:10:00:21  now
81d2e07b  -               -         192.0.2.34   02:00:5e:10:00:34  now
c4405a19  -               printer   192.0.2.40   02:00:5e:10:00:40  2026-12-20 18:05
```

## 9. Hard cases

| Case | Behaviour |
|---|---|
| A phone changes its MAC | A new device. The old one becomes "not seen". linkwatch does not join them: a guess could join two persons. Android keeps one address per network by default [S5], Apple devices too on a network with a good password [S6], so at home this is rare. The mark "private address" explains it |
| One device with two addresses | One MAC = one device with both addresses (at most 8). A laptop with cable and Wi-Fi has two MACs = two devices; a person can give both a label |
| The same IP for two devices | Two devices. Each keeps the IP with its own last time. That is normal after a DHCP change, so there is no warning. The table has one MAC per IP at a time, so a real conflict shows as two devices with the same IP and changing times |
| A router or repeater that answers for others | One MAC with more than 8 IPv4 addresses in one read: one device, mark "answers for other addresses too", the first 8 addresses. The devices behind it are not in the list. The count of today has the same limit |
| A device that is asleep | "Not seen since". The span ends after 45 min. No text says "left" or "off" |
| Two linkwatch hosts | Each has its own list, yes, period and delete. Each is one device in the list of the other. Two sweeps = two times the packets. `compare`, sessions and packs do not have the list |
| A changed home network: new router | `RouterChanged`: the recording waits. After the person confirms the new router in home mode, linkwatch asks again. With a yes, the home list goes on under the new router: the devices are the same. With a no, the old list stays and ends by automatic delete |
| A changed home network: a move | Home mode says "other network". A new yes makes a new list; the old one stays with its own period until it ends or is deleted |
| Home mode is turned off | The yes for the home does not count: "waits for home". The list stays and automatic delete goes on |
| A public network with the name of the home network | Another router MAC = `RouterChanged`, never home. The home yes does not count, no sweep. The stronger warning has an extra line (§5.2). The same name, router MAC and subnet: not visible, §3.2 |
| linkwatch starts before the network is known | Counts only. The question and the recording wait for good facts. No later read fills the gap, and the kernel entries from before the start do not count (§4.1) |
| Off, or delete, while a sweep runs | The generation changed: the sweep stops before its next group of 32, its result and the held sightings are dropped. A test starts a sweep, turns off, and checks the file |
| The network changes during a sweep | The same, by the check of the network before each group and by the 90 s |
| Masking after a month of raw data | §6.1: the full file is replaced. A test searches the bytes of the directory for the old values |
| The clock jumps back and automatic delete runs | §6.2: the run age decides; nothing goes too early |
| A name with control characters or HTML | §4.2 item 4: `?` or dropped before it is stored. The label of a person can have `<`; the page shows it as text, the command through `printed` |
| "Delete one" of a device that is here now | It comes back within a minute; the question says so and offers "do not store it again" |
| Two paths in one subnet | One sweep, the cable first, as today. The passive read is for each path. The same MAC on both paths = one device, `on_path` has both |

## 10. Context list

| Point | Answer |
|---|---|
| Calibration | None before the first use: the list makes no finding. Task 0694 stores nothing for it. To test on a real network: the 45 min of `QUIET` with sleeping phones, and how many devices the passive list finds. Until then "not seen" is not a proof of absence |
| Linux and macOS | Linux: all rows of §4. macOS: no list (router MAC and neighbour table missing). Windows: later |
| Second device | §9: own list on each. The answer time can be compared in direction only, not in level: two hosts have two paths |
| Cable and Wi-Fi | Both. One yes for one router. The answer time over Wi-Fi includes the radio of this computer, so the list names the path |
| No data | Three states: a value; missing (field absent); not read (`reader_state` of task 0667 when it is there, without a value of a device). "No devices" and "could not read" have different texts |
| Change after calibration | New adapter: same yes, because the identity is the router. New router: a new yes. New place: a new network |
| Load and privacy | §7.1 and §8. The sweep never runs together with a speed test or a scan |

## 11. Steps

| Task | What | Needs | Model |
|---|---|---|---|
| [0691](../../tasks/0691-device-history-store.md) | The file, its rules: spans, limits, delete, masking, automatic delete | – | Opus (private data) |
| [0692](../../tasks/0692-neighbour-table-and-answer-times.md) | Neighbour table over netlink, answer time per address, sweep that can stop | – | Sonnet |
| [0693](../../tasks/0693-which-network-may-be-recorded.md) | The rule of §3 in `lw-core` | – | Opus (private data) |
| [0694](../../tasks/0694-record-the-device-history.md) | The recording in `lw-run`; no value in logs, alerts, sessions | 0691, 0692, 0693 | Opus |
| [0695](../../tasks/0695-device-names-and-makers.md) | Names (D2) and makers | 0694 | Sonnet |
| [0696](../../tasks/0696-device-history-api.md) | API, rights, tests for guests and packs | 0694 | Opus |
| [0697](../../tasks/0697-linkwatch-devices-command.md) | The command, LIMITS, STORE, INSTALL | 0695, 0696 | Sonnet |

0691 to 0693 can run at the same time; so can 0695 and 0696. No feature flag: without a yes the code does nothing. The page comes in the UI pass; a release before it has the command.

## 12. Decisions for the owner

**Decided by the owner on 2026-12-22: D1 a, D2 a, D3 a.** The owner accepted the store format (section 7, ADR 0026) too.

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | What is the default at home? | a) off until a person says yes to the warning; linkwatch offers it when home mode is turned on; b) on at home after the warning was shown, with "turn off" | **a.** The list shows who is at home. A service without a screen cannot know that somebody read the warning, so b would store before that |
| D2 | Where do names come from? | a) labels, and one question per device and day to the DNS server in the home network; b) labels only; c) a, and also listening to mDNS | **a.** It costs about 30 small questions per day and no value leaves the home network by linkwatch. mDNS needs a shared port and more code; it can come later |
| D3 | Automatic delete at home? | a) 90 days after the last sighting; b) off; c) 30 days | **a.** A visitor who comes once a month stays in the list, and an old phone goes. The file stays below about 0.5 MB. b keeps the times of guests without an end |

Decided here, because each can be changed later without a new format: the 7 days and the hidden values are **selected already** in another network, not only named; "everyone" cannot read the list; no sweep in another network while home mode is on, also with `lan_s > 0`; no list on a VRRP router.

## 13. Sources (read 2026-12-22) and what is not checked

- [S1] RFC 5798, section 7.3 (VRRP addresses): <https://www.rfc-editor.org/rfc/rfc5798>. [S2] arp(7), the times and limits of the table: <https://man7.org/linux/man-pages/man7/arp.7.html>.
- [S3] Kernel source, branch `master`: `net/core/neighbour.c` (`neigh_event_ns` sets `NUD_STALE`), `net/ipv4/arp.c`. [S4] RFC 6303, private reverse zones: <https://www.rfc-editor.org/rfc/rfc6303>.
- [S5] Android, MAC randomization: <https://source.android.com/docs/core/connect/wifi-mac-randomization-behavior>. [S6] Apple, Wi-Fi privacy (from a search result; the page itself was not read): <https://support.apple.com/guide/security/secb9cb3140c>.
- Maker list: `hwdb.d/20-OUI.hwdb` in the systemd repository (size 3 206 481 bytes).

**Not checked:** a real run of any part; how many devices the passive list finds in a home; if each distribution installs the maker file; HSRP and other shared router addresses (task 0693 looks for their ranges);
which home routers answer reverse questions with a name; the CPU time of the read; the law in any country; MT5 and MT7 of the macOS observer. All sizes are estimates.
