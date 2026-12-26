# linkwatch module contracts

Linux-only network path monitor. Targets x86_64 and aarch64 (Raspberry Pi), static musl builds.
Shared types: `crates/lw-model/` (records, `Msg`, `freq_to_channel`, `subnet_cidr`), `crates/lw-config/`, the pure core
`crates/lw-core/` (classify, analyze, verdict, compare; depends only on lw-model; its two optional features pull in a derive
crate and no more: `ts` (ts-rs bindings) and `clap` (`ValueEnum` on `pack_rules::Audience`, turned on only by lw-support-report); both do no IO), the sensing adapters
`crates/lw-sense/` (probe, link, wifi, host, lan; depends only on lw-model and `crates/lw-clock/`, the host clocks and the boot id), `crates/lw-live/src/lib.rs` (owned by the coordinator, do not edit;
ask in your report if you need a change). Every module below is a crate (`lw-*`); the crate list, what each may import and
where its files are: [ARCHITECTURE.md](ARCHITECTURE.md) section 3.0.

Rules for every module:
- No panics on bad input from the kernel, network, disk or files. Return errors or "fail" results.
- No `unwrap()`/`expect()` outside tests, except on values proven valid in the same function.
- No shelling out to `ping`, `iw`, `ip`, `curl`. Use sockets, netlink, sysfs, procfs.
- Async code uses tokio. Blocking syscalls longer than ~1 ms go through `spawn_blocking`
  or non-blocking sockets with `AsyncFd`.
- Every timeout is explicit. Nothing may hang forever.
- Dependency stack (pure Rust, except `ring`): tokio(full), serde, serde_json, toml, anyhow, thiserror,
  tracing, tracing-subscriber, socket2(all), libc, netlink-sys, nix, clap, futures, chrono,
  axum 0.8, flate2, fd-lock, sd-notify, uuid, tokio-stream, zbus, hyper, hyper-util, tower-service,
  qrcodegen, sha2, getrandom, sdjournal (+ tempfile, ts-rs in dev). Optional,
  by cargo feature: `router-audit` = md-5, snmp2 (crypto-rust); `cve` and `alerts` = rustls,
  ring, tokio-rustls, webpki-roots (the crate `lw-tls`, built only with one of them). All three
  features are in `default`. `cargo build --no-default-features` at the root builds no TLS crate and no SNMP crate. Only
  `ring` (C and assembly) needs a C compiler; for a musl target, see ADR 0019.
- A closed set of values is an enum, and a `match` on it has no `_ =>`. Data from outside has an explicit
  unknown variant. This applies to new and touched code.
- Unit tests for parsers and state logic. Mark tests that need real network/root with `#[ignore]`.

## Session format (every writer and reader)

`meta.json` and every stored line carry the format version `v` (`model::SCHEMA_VERSION`, now 1;
every linkwatch release so far wrote 1). The one reader rule is in
`crates/lw-model/src/stored_line.rs`: `readable(v)` decides by the version `v`, and
`Envelope::from_line` reads a whole line (the light view `LineHead`, `v` and `seq` only, gives
the version when the full parse fails). Every reader applies it: the full load, the live tail,
the line count of the cap (`session::Capped`), the hop seed and the web endpoints. A newer line
is never counted as a kept line.

The unit, the base, the period, the form of "not read" and the first reader of each stored value: one row in
`crates/lw-model/src/catalogue/` (task 0864). A field without a row fails a test.

- A new field is `Option` or `#[serde(default)]`. A reader ignores fields it does not know, so
  old and new lines of the same version load in both directions. No version step.
- A new value of a stored enum needs a form that old readers can read: an old value and a new field beside
  it. `Verdict::RouterOrBeyond` is stored as `mixed` and `router_unproven` (ADR 0027,
  `crates/lw-model/src/model/verdict_stored.rs`; test
  `an_old_reader_parses_every_stored_verdict_and_this_one_gets_it_back`). Read `summary.json` only with
  `store::read::summary`, which gives the full names back.
- A new stream is optional for the loader: a session without its files loads.
- A renamed or removed field, or a field that changes its meaning, needs a version step, and the
  reader of the new version keeps a reader for the old form.
- A line with `v` greater than the reader's version is not read: its fields can mean something
  else. The reader counts it, and the report names it in `monitor_gaps` ("lines of a newer
  session format skipped"), apart from malformed lines; the web endpoints that read stream
  files return it as `newer_lines`, also for the days that the line limit leaves out. A line
  whose `v` is above the reader's version is newer, also when its other fields do not parse. A version step keeps the fields of
  `meta.json`, so an older reader still lists the session.
- `null` in `link`, `rx_delta` or `tx_delta` of a sample is "nobody read it": not "no link", not 0 bytes
  (task 0628, `docs/design/platform-signals.md` 5). Linux always writes the object and the numbers. The
  keys stay required: a line without one is malformed. A reader before task 0628 cannot parse a
  `null`, so only a line with `v` 2 may have one. No version writes it yet.
- Golden fixtures pin it: `testdata/golden/` sessions load with their `expect.json` (C3, task 0308).
  `frozen-v0.13.0` was written by the v0.13.0 writer, and `upgrade-v0.13.0` holds one run of
  v0.13.0 and one run of a later writer in one session. Their lines are frozen: never write them
  again (their `generator/` folders show how they were made). A rename of a field that their
  lines carry (samples, events, heartbeats, one speed result) makes them fail; they have no
  Wi-Fi, host, survey, scan or LAN lines.
- `start.gap_s`: writers before task 0331 counted it from the last heartbeat only. The readers
  (`session::restart_gap`, full load and live tail) cut it to the time since the last sample or
  event line of the run written before (by `seq`), so old and new sessions give the same gap.
  No version step. Known limit: the web event timeline reads the raw events and shows the stored
  `gap_s`.
- `start.gap_s` and a clock step (task 0827, `lw-store/src/restart_clock.rs`): with the same known
  boot id in `prev_boot_id` and `boot_id` the store checks the value against the boot clock (the
  optional `boot_ns` of the `heartbeat` file) and the monotonic clock of the last line. With
  different ids, or none, it is a wall clock difference that nobody checked; an evidence bundle has
  no boot id and says `gap_unchecked: true`. It is absent when a step can have made it false and the
  true time is not known; never negative. Equal ids prove a check only for a `start` written since
  0827: a reader cannot tell an older one, whose value can be false after a step. Two known cases
  store a false value with equal ids and no mark:
  - A step after the last line that is as long as the sleep: it looks like the sleep, or hides it.
  - A step back before the last line and the same step forward after it. The gap counts from the
    heartbeat, so it is too long (for example 12 s for 3 s).
- `meta.signals` and the event `signals` (`SignalSet`, `crates/lw-model/src/signals.rs`, ADR 0024): the
  signals that the platform gives. No field: the full Linux set. Ask only
  `SessionMeta::missing_signal` and `SignalSet::why_missing`: a signal in neither list, or in both,
  is missing. A reader drops a signal name that it does not know; an unknown platform or reason
  reads as `other`. A reason is always a string; more detail goes in a new field. The stored names never change. No version writes them yet, and no analysis reads
  them: `v` stays 1 and `readable(2)` is false until the last build item (task 0632).
- `meta.adapters` (`AdapterId`, `crates/lw-model/src/adapter_id.rs`, task 0662): the adapter, driver and
  kernel of each path, read by `lw-sense` `adapter_id.rs`. A stored entry never changes. The first
  read of each run, and a read with other values, add an entry with its time `since`: at most 64 for each
  path, old confirmations go first (task 0698). An entry has no end, and a new one can come 10 s after the
  change (later when the driver does not answer): a `since` before the start of the run means "not
  confirmed in this run". An `antennas` that only one of two entries has is no adapter change.
  Ask only `SessionMeta::adapter_at`: `None` is "adapter not known" (an older session, or a time before the first read), never "the same adapter". A value
  without its key was not read. No serial number, no MAC, no USB path in the values; `iface` is the
  path name, as in `targets`. Guests get no `kernel` and no `driver_version`; the support pack has none of it.
- The event `reader_state` (`ReaderStateEvent`, `crates/lw-model/src/model/reader_state.rs`, task 0667): a reader
  of the host is `on`, `off` (config), `not_here` or `failed` (three failed reads in sequence). `on` needs a
  value that was read, and `no_answer` that no answer came; a path that is down sends no STUN request, and
  each such 5 minutes are a failed read. A Wi-Fi state without `iface` (the host has no Wi-Fi path) ends with
  the first state of a path. Ask only
  `reader_state_at_end`: `None` is "not read" (an older session, or no result yet), never "on". An unknown
  name, state or cause reads as `other`. At most one event per reader and path in 10 minutes: a change in
  between comes with a later read, with its time in `since` and the hidden changes in `changes`. A reader
  says each state again in each new session and after a restart. `dns_servers` has two counts and never
  an address. A new reader: a value in `ReaderName` and one call of `Ctx::note_read`.
- `counters.links[].tx_watchdog` (`TxWatchdog`, `crates/lw-model/src/model/tx_watchdog.rs`, task 0650, Linux): the counters
  `/sys/class/net/<iface>/queues/tx-*/tx_timeout`. Absent is "not read"; `reader_state` of `tx_watchdog` says if the source
  is missing (`not_here`, `no_source`) or did not read (`failed`). `grew` is the growth
  since the last line that has the field: `secs` of the line does not apply to it. It is exact for the queues that sysfs
  shows at both reads; a queue that comes, counts and goes between them is not in it. `why` absent: no other limit.
  `first_read`: the first value of this name since the reader started, so no `grew`. `new_adapter`: the interface index is
  another one, so no `grew`. `counter_restart`: a counter is lower than before; no `grew`, and it is never a repair.
  `after_gap`: reads between gave no value; `grew` covers the whole gap, and no line says when in it the kernel counted.
  `queues_changed`: queues came or went; `grew` is a lower limit from the queues of both reads, and it is absent when that is
  0 or when there was a gap too. `other`: a cause of a newer version; take `grew` as not known. `meaning:
  not_known` (total 0) is never "the adapter works": a driver without a watchdog gives the same 0, and no file of the kernel
  tells the two apart. A list of drivers would be false: `macb` has a watchdog in the master branch and none in Linux 6.12.
  Guests and evidence bundles never get `total`.
  **When the kernel counts** (`dev_watchdog` in `net/sched/sch_generic.c`, read in 3.3, 4.19, 5.7 and 6.12): the driver has
  `ndo_tx_timeout`, the interface has a carrier, a transmit queue is stopped, and its last packet started longer ago than
  `dev->watchdog_timeo`. A check adds 1 to one queue only, and a queue that stays stopped adds more: the count is no number
  of outages. **The waiting time** is 5 s by default (`__netdev_watchdog_up`: a value of 0 or less becomes `5*HZ`). A driver
  changes it when it sets `watchdog_timeo`: `genet` 2 s; `e1000e`, `igc` and `r8152` set 5 s. No file gives the value in use.
  The count comes after the waiting time and up to about 1 s of timer rounding. Before Linux 6.10 the check runs only once
  in each waiting time, so it comes after up to two of them (10 s) and the rounding; a kernel of a distribution can differ.
  **What it does not say:** which side stopped the queue. Pause frames of the switch can stop it too (by reading, not
  tested), so a count alone does not clear the network. `mac80211` and `brcmfmac` have no `ndo_tx_timeout` in 6.12: such a
  Wi-Fi path gives 0 always.
- `counters.host` (`HostCounters`, task 0677, Linux): each value is the change since the read before; absent is "not read", never 0,
  and the name is then in `not_seen` (not for the first read, a lower value or another set of CPUs: the source is there).
  `softnet_time_squeeze` counts times, not packets, and nothing was lost. `cpu_full_stall_us` is 0 on each kernel since 5.13:
  the kernel does not define it for a whole host, so 0 is no result. `icmp6_*`, `udp6_*` and `ip6_*` come from
  `/proc/net/snmp6`: no file means that IPv6 is not in the kernel or is off since boot. With `disable_ipv6` the file stays,
  and 0 is what the kernel says. `udp6_in_errors` includes `udp6_rcvbuf_errors`.
- `counters.packets` (`PacketCounters`, `crates/lw-model/src/model/transport_counters.rs`, task 0683, Linux): the packets of the
  whole host, sums of all programs. Read an absent field in this order. No `packets` in the line: nothing is known (an older
  version, `read_timeout`, or a system that is not Linux). The name in `not_seen`: the change is not known (no source, no right, a lower value than
  before, or no value at the read before). Else the counter did not change. A line without `secs` has 0 for each counter that
  was read: the comparison starts there (also when a path joins). `tcp_curr_estab` is a level and is in each line.
  `tcp_out_segs` is the base of `host.tcp_retrans`; the two come from one read of the file, and both count segments.
  **`tcp_in_segs` counts packets after GRO joined segments that came together, so a share of `tcp_in_segs` and
  `tcp_out_segs` is not a loss.** `tcp_estab_resets` also counts open connections that ended without a reset.
  `links[].packets` has the same rule, with `<iface>:<name>` in `not_seen`; it has no own `reader_state`.
- `counters.sockets` and `counters.links[].igmp` (task 0683, Linux) are levels, read each 60 s. No `sockets` in a line: not
  due, or not read as `packets`.
  In a line with `sockets`, an absent field and an absent `igmp` have their name in `not_seen` (or `<iface>`: no such path), 0 is a value. No
  `conntrack_count` means that the firewall of the kernel has no table of connections, or no right to read it: never "0
  connections". `igmp.groups` is a count; the address of a group is never stored. `counters.tcp_settings` is in one line of a
  run. The `reader_state` of `proc_snmp`, `proc_netstat`, `sockets`, `conntrack`, `igmp_groups` and `tcp_settings` says why a
  source gave nothing. Three cases have only the name in `not_seen` and no cause: `sockstat6` (`tcp6_inuse`, `udp6_inuse`),
  `conntrack_max`, and one absent TCP setting beside another that was read.
- `counters.cpu`, `counters.own`, `counters.links[].interrupts` and `counters.system` (`crates/lw-model/src/model/cpu_counters.rs`,
  task 0684, Linux): what the measuring host did. No field grows with the count of CPUs, and no name of a device, disk or
  program is stored. An absent field has the rule of `packets`: first the group, then `not_seen`, then "it did not change" (for
  a share: 0 %). Levels are in each group, 0 also: `procs_running`, `procs_blocked`, `own_rss_kb`, and in `system` all but `disk_*`.
  - `cpu_busiest_pct` is one CPU; the other shares are of the time of all CPUs. Waiting for a disk is idle time, stolen time is
    busy time, and `guest` counts one time. After a CPU went off or came back, each share is not known for one line.
    `net_softirqs_busiest_pct` is a part of `net_softirqs`; it is absent with it and is never in `not_seen`.
  - `interrupts` has the lines of `/proc/interrupts` that `msi_irqs` of the adapter names, or else those with its whole name,
    alone or with a queue (`eth0-rx-1`). Names count only for an interface with `device` in `/sys/class/net`: the line `eth0` in
    a container can be that of the computer. When another interface of the host can also own such a line (`lan-2` beside `lan`), the
    count of both is not known. `<iface>:interrupts` in `not_seen` is
    "not known", never 0: the interrupts of a USB adapter are those of the USB controller, which other devices share. Two ports
    of one PCI device can share a count. An adapter under load can work without interrupts (NAPI), so 0 is no fault.
  - `own_cpu_wait_us` and `own_forced_switches` are sums over the threads: the files of the process have only the main thread.
    Both are lower limits: a thread counts only between two reads in a row that both have it, and its total is never a change.
    The part of a new thread before its first read, and the last part of one that ended, are not in the sum.
  - `system` comes each 60 s; its own `secs` is the time of `disk_*`. The disk is the block device with the session, and it counts
    the work of all programs. A session on tmpfs, btrfs or overlay has no such device: the names are in `not_seen`. On an
    encrypted volume or LVM the values are those of the mapped device. `fs_errors` is a total of ext4 that can be older than the run;
    guests and evidence bundles never get it.
  - `virtual_machine` is in one line of a run. Absent in all lines is "not known" (ARM has no such flag), never "no".
  - `reader_state` of `proc_stat`, `softirqs`, `irq_pressure`, `interrupts` (for each path), `own_cpu`, `own_wait`, `own_status`,
    `cpu_governor`, `cpu_idle`, `swap`, `session_disk`, `fs_errors` and `virtual_machine` has the cause.
- **A system without the files of tasks 0683 and 0684** (each one that is not Linux, task 0848): no line has `packets`, `cpu`, `own`,
  `sockets`, `igmp`, `system`, `virtual_machine` or `tcp_settings`, and `not_seen` does not have their names. The one statement for the run is `reader_state` of the
  readers that these two entries name: `not_here` with `not_built`. Linux without one of the files is another case: the names stay in `not_seen` of
  each line that was due, and the cause is `no_source`. With `host_s = 0` the state is `off`, and there is no line.
- The manager event `connect_status` (task 0677) has the codes of wpa_supplicant: `auth_status`, `assoc_status` (IEEE 802.11
  status codes) and `roam_ms`. A code that is absent was 0 (success) or was not in the signal. `auth_status` is no proof of a
  refusal: with WPA3, 126 and 127 are a normal first step and 76 asks for a token. **No `connect_status` never means "no failed
  connection":** the standard unit may not read wpa_supplicant (`not_seen` with `permission`), and iwd sends none. A `gap`
  can hide some: at most 30 in 10 minutes are stored, beside the 60 other events of the source; each bound has its own `gap`.
  A code whose interface name is not known is never stored without it: it waits for the name while the reader goes on, and is
  counted in `gap` when the name does not come. Its `ts` and `mono_ns` are of the write,
  as for each line, so it can be late, and stand after a later `disconnect`. **The delay is not stored.** The lookups run one after
  the other, at most 2 s each, and one answer is for all codes of its device. So with one device the delay is at most about 2 s.
  When the sender of the signal is not known yet, the reader first asks the bus who owns the name of the source,
  also at most 2 s (`Check::Ask`, `crates/lw-sense/src/managers/inbox.rs`). Then the delay is at most about 4 s.
  With more devices a code also waits for the lookups before its own: the list holds 30 codes, so at most about 60 s for 30
  devices. The lookups and health calls for other events hold the reader and add to it, at most 2 s for each call. These times
  do not count a sleep: when the computer sleeps during the lookup, the line has a time after the sleep, so the delay is longer
  by the whole sleep. The time of a `disconnect` does not depend on a `connect_status`. No `roam_ms` never means "no roam": wpa_supplicant gives it only for a roam that it started itself, not for one of the driver.
- The event `radio_notice` (`RadioNoticeEvent`, `crates/lw-model/src/model/radio_notice.rs`, task 0649): the
  kernel said "no beacon" or "no acknowledgement" on a Wi-Fi link (nl80211 CQM). It is a symptom of the link
  between the adapter and the other radio. It does not say which side failed: the adapter, its driver, power save
  or load of this host can cause it. No reader may name the access point from it. `wifi_notices` `on` in
  `reader_state` says only that the source is open. Ask only `radio_notice_support`: `NotRead` (an older session,
  or no open source), `NotKnown` (open, but this driver sent none yet) or `Sends`; the first two are never "no
  loss". The kernel does not send "no beacon" in a scan, or on a link of Wi-Fi 7 with more than one radio link; "no
  acknowledgement" can be about a direct peer (TDLS). At most 10 events in a burst for each path and kind, then
  one in 10 s: the count of the others is `lost` of a `gap`. A `gap` without `lost` says that messages before it
  can be missing: the kernel dropped them, they could not be read, or the group was opened again (an interface
  has a new kernel index: a reload of cfg80211 ends each membership without an error). After such a
  `gap` a second `on` is not stored when the state did not change: the `gap` and a `task_restart` mark the time.
  linkwatch only listens: it never sets a CQM threshold.
- The events `late_reply` and `reply_ttl` (`LateReply`, `ReplyTtl`, `crates/lw-model/src/model/probe_detail.rs`, task 0668) and the
  field `ProbeResult.refused`: the detail of the echoes of the tick. Collected only: nothing reads them yet, and `ok`, `err`,
  `rtt_ms` and the path state are the same without them. No address is stored: `refused.by` is the role of the sender, `probe` and
  `index` name the target.
  - `refused` is stored for `gw`, `isp` and `gw6` only: `net` and `net6` keep counts of all targets. Of two refusals the one that
    ended the probe is stored, else the first. `refused` can stand beside `ok: true` (an answer came after it). No `refused` never means "nobody refused": ask
    `reader_state` of `echo_errors` first.
  - `late_reply`: the answer came in the 3 s after the time limit. The sample keeps `timeout`. At most 64 echoes wait at a time; the
    counters line has the count of the others (`echo_late_unwatched`) and of the answers with a wrong token (`echo_wrong_token`).
  - `reply_ttl`: three equal values in sequence that differ from the last stored one. Ask `reader_state` of `echo_ttl` first. The first
    value of a target in a session is an event too, without `before`; also after a new address or a restart of the service.
    `tick` is the tick of the first answer with the new value. The event can come long after it, so sort by `tick`. The stop
    stores the last stable value of each target that no event has yet: the last event of a target is its state at the end. It
    is not known after a crash (no `stop`), before a `task_restart` of the probes, and when the values changed with each answer.
  - Both events share one bound for each path: 60, then 1 in 10 s. `left_out` counts the tries that the bound refused; a change
    of the TTL that stays is tried again, so it is not a count of changes. The last values at the stop are over the bound.
- `router.wan_rx_bytes`, `wan_tx_bytes`, `wan_rx_pkts` and `wan_tx_pkts` are the counters of the router as it gave them (32-bit ones
  overflow or stop at the limit); guests and evidence bundles never get them. `counter_reset` absent is
  "not compared, or not certain", never "no reset". It is usual for small totals: `false` needs a total that
  no line reaches from 0 since the poll before. A router with only 32-bit byte totals gets no mark, except
  when a total leaves the 32-bit limit where it stood; the raw totals are stored.
- `router.no_rate` (`NoRates`, `crates/lw-model/src/model/no_rate.rs`, task 0833): the cause of each WAN rate that is absent in the
  poll, for each rate alone. A rate has a value or a cause, never both. No rate and no cause is "not known" (a line before
  task 0833). Two causes at the same time: the first one in the order of the enum is stored, and a sleep of this host goes
  first after `first_poll`. No cause blames the router or the network: `failed_polls`, `no_answer` and `slow_answer` can come
  from this host too. An unknown cause reads as `other`. Size for one week at a poll each 15 s: 0 bytes for a poll with four
  rates, 3.8 MB for a router without counters (with the shortest pause, 5 s: 11.4 MB). Guests and evidence bundles get the codes as they are.
- The event `router_facts` (`RouterFactsEvent`, `crates/lw-model/src/model/router_facts.rs`, task 0687): what the
  router says over UPnP: NAT, kind of connection, idle time, count of port rules, IPv6 firewall, `BOOTID.UPNP.ORG`.
  The full set, at the first whole read of each router and at each change; one read each hour. All of it, `iface` too, is
  of the router that answered: another host in the address of its description is another router, and nothing of the one
  before stays. A new `restart_number` comes with values that can be from before the restart (up to one hour old). A value is in the event
  or has a cause in `no_value`: `not_offered`, `refused` and `no_value` are "the router does not have it",
  `no_answer` and `not_asked` are "not read". A cause is never 0 or "off". `port_rules_at_least`: the count is the
  limit of one read (64). It is a statement of the router and not a measurement. Guests and evidence
  bundles get only `iface`.
- The event `public_addr` with the source `upnp` (task 0687): the outside address that the router says, asked after
  each poll. The hash has the salt of the session, so it compares with a hash of the source `stun`. The class is
  `cgnat`, `private`, or `unknown` for a global address; never `public`, which the analysis reads as "seen from the
  internet". A new address is an event when two answers in sequence have it.
- A rate over the counters of another device needs the real time with the sleep of the host
  (`lw_clock::boot_ns`), never `Instant` and never the wall clock (`crates/lw-router/src/poll_time.rs`, task 0824). A
  counter of this host stands still in a sleep: its time is `mono_ns`.
- Daily summaries (`<session>/daily/YYYYMMDD.json`, ADR 0013 D6): the same rules with their
  own version `DAILY_SCHEMA_VERSION` (`crates/lw-model/src/daily_summary.rs`, `daily_readable`).
  A newer file is skipped and counted (`session::daily::read_all`), and never built again. Only
  `session::daily` writes them, with `write_atomic`, on the heavy queue. `testdata/compat/daily-v1.json`
  is frozen: never write it again.
- Evidence bundles (`<session>/evidence/<key>.json.gz` and `index.json`, ADR 0018): the same
  rules with their own version `EVIDENCE_SCHEMA_VERSION` (`crates/lw-model/src/model/evidence.rs`,
  `evidence_read`). Lines are redacted at write time by the allow-list of
  `crates/lw-store/src/evidence/redact.rs`: a record or event kind of a newer version keeps only `ts`
  and `type`. A new field or kind does not compile until this list and the guest view
  (`crates/lw-web/src/api/guest_view.rs`) name it; the header of each file has the steps (task
  0751). Only `lw-store` `evidence/index.rs` writes the index; only `session::evidence` reads
  bundles for a surface, and a file of a higher `v` is skipped as "newer bundle format".
  `testdata/compat/evidence/` pins one v1 bundle and one v1 index: never write them again.
  Retention (`crates/lw-store/src/retention/bundles.rs`) lists the bundles of a session from its
  index. When the index does not read (broken, or a newer `v`), none of its bundles is listed, so
  none is deleted, and their file bytes count in the retention total as `other_bytes` (review 0483
  r1 f3): the budget may delete more day files to make room for files it cannot delete, and
  `over_budget_bytes` stays high until the index reads again.
  Readers (task 0427 part b): the CLI, the web API and the support pack read through
  `session::evidence` (`EvidenceView`) only; the pack opens no bundle file. A pack carries only the
  bundles of the incidents it lists, and only those files are opened. Only the Owner role, the CLI
  and an `admin` pack (after it is built) write `read/<key>`; a failed mark never fails a read, and
  one unreadable bundle is skipped as malformed. The CLI never makes the evidence dirs; the service
  may. `isp` and `landlord` packs get a time line and log fact template ids and times, never bundle
  text.
  Report part (task 0427 part a2): after the summary of a day is written, the summary job matches
  the `not_made` entries of that match day to the summary `outages[]` and names the `report`
  triggers (`session::evidence::report_part`, the one match rule); lw-store only stores the result
  (`evidence::set_report_parts`, still through `index.rs`). The job runs once more for the match
  day of a `not_made` entry while a day file of that day exists. At most `MARK_BUNDLES_PER_DAY`
  (50) mark bundles per onset day; more are `not_written`/`mark_limit` with a log line.
  Builds (task 0610): the process builds one bundle at a time (`evidence/jobs.rs`, `turn`). A session
  has one builder: its open store, the job of its close, or the recovery of closed sessions
  (`evidence/closed.rs`), which leaves an open session and a session with a job alone. Retention
  keeps the days of the `pending` entries of every session (`evidence::protected_days`).

## Agent A: measurement (`crates/lw-sense/src/probe/`, `crates/lw-sense/src/link.rs`, `crates/lw-sense/src/wifi/`, `crates/lw-speed/src/lib.rs`)

```rust
// crates/lw-sense/src/probe/icmp.rs  — unprivileged ICMP (SOCK_DGRAM, IPPROTO_ICMP), bound to interface
// with SO_BINDTODEVICE. Verify reply type, sequence and a random payload token;
// ignore foreign/duplicate replies; reply after timeout => fail("timeout").
// IPv4 only: an IPv6 dst => fail("ipv6_unsupported") (probe::IPV6_UNSUPPORTED), no socket opened.
pub async fn ping(iface: &str, dst: IpAddr, timeout: Duration) -> ProbeResult;
// `ProbeResult.host_ms` (task 0641, Linux; icmp6.rs too; code: probe/echo.rs, probe/stamp.rs): the part of the
// RTT that this host took, from kernel time stamps. None = not measured (a stamp is missing or
// impossible), never 0. ok, rtt_ms and err never depend on a stamp.
// `probe::KeepOn` (held by the run) keeps the stamps of the kernel on between two echoes.
// `ping_in_tick` (task 0668; icmp6.rs too) is the echo of the tick, and only of the tick: the same result, who refused
// it, the TTL of the answer, and after a timeout the open socket (`probe::late::Waiting`) for a late answer.
// The TTL-limited probe of ISP-hop discovery (IP_TTL + IP_RECVERR / MSG_ERRQUEUE) is
// `pub(super) probe_ttl`: internal to `probe`, no public contract.

// crates/lw-sense/src/probe/tcp.rs — TCP connect bound to interface; refused counts as ok (host reachable).
// `host_ms` (task 0642, Linux; tcp6.rs too): connect time - the time of the kernel from SYN to SYN-ACK. None = not
// read: refused, a repeated SYN, a kernel below 5.4 or with a short answer. Never negative.
pub async fn connect(iface: &str, dst: SocketAddr, timeout: Duration) -> ProbeResult;

// crates/lw-sense/src/probe/tcp_info.rs — `TCP_INFO` of a socket that the caller has open; no `sock_diag`.
pub fn of_download<S: AsFd>(sock: &S) -> Option<SpeedTcp>; // None: not read

// crates/lw-sense/src/probe/dns.rs — minimal hand-built DNS A query over UDP bound to interface.
// IPv4 server only: an IPv6 server => fail("ipv6_unsupported"), no socket opened.
pub async fn query_with_answers(iface: &str, server: IpAddr, name: &str, timeout: Duration)
    -> DnsReply; // { result: ProbeResult, answer: Option<DnsAnswer>, a: Vec<IpAddr> (A records) }

// crates/lw-sense/src/probe/mod.rs
pub mod icmp; pub mod tcp; pub mod dns;
/// First hop after the gateway that is not private-LAN (walk TTL 2..=4 towards 1.1.1.1).
/// IPv4 walk only: an IPv6 gateway => None and a warning.
pub async fn discover_isp_hop(iface: &str, gateway: IpAddr, timeout: Duration) -> Option<IpAddr>;

// crates/lw-sense/src/link.rs — sysfs/procfs/getifaddrs, synchronous and cheap.
pub fn read(iface: &str) -> LinkState;            // never panics; missing iface => present=false
                                                  // IPv6 part from /proc/net/if_inet6, ipv6_route (link/ipv6.rs)
// "Not read" has its own answer, never an empty list, `Other` or 0 (task 0627). Linux always gives a role.
pub fn detect_role(iface: &str) -> Option<IfaceRole>; // /sys/class/net/<if>/wireless or phy80211 => Wifi
pub fn list_candidates() -> Option<Candidates>;    // physical ifaces, skip lo/docker/veth/br/tun
pub struct Candidates { pub paths: Vec<(String, IfaceRole)>, pub no_role: Vec<String> } // no_role: not measured, one note
pub enum IfaceIndex { Known(u32), Gone, Unreadable } // Gone is a driver reset, Unreadable is no information

// crates/lw-sense/src/resolvers.rs
pub fn resolv_conf_servers() -> Vec<Ipv4Addr>;      // skip 127.0.0.0/8; also read /run/systemd/resolve/resolv.conf
// crates/lw-sense/src/resolvers6.rs — the IPv6 servers for `dns6` (per link, then global); no link-local.
pub fn v6_for_paths<'a>(ifaces: impl IntoIterator<Item = &'a str>) -> Vec<Ipv6Addr>;

// crates/lw-sense/src/probe/v6.rs — the IPv6 round of one path (ADR 0012, collect only).
// `Net6` is the socket factory (`Kernel`, or a fake in tests). None: not measured (off, no global
// address, nothing to probe, or over `round_limit(timeout)` = timeout + 50 ms).
pub async fn round<N: Net6>(net: &N, mode: Ipv6Mode, iface: &str, plan: &Plan6<'_>) -> Option<Round6>;
// Error code by stage (review 0228 r1 f1, r2 f1): a socket, bind, local connect or send error, and
// a TCP connect(2) that fails at once, is local (`is_local_error`, not loss). After the request
// left the host: EACCES/EPERM => "prohibited", another TCP error after EINPROGRESS => "tcp_failed".

// crates/lw-sense/src/wifi/ — nl80211 over generic netlink, hand-written (libc netlink socket + TLV parsing).
pub struct Nl80211 { /* socket, family id */ }
impl Nl80211 {
    pub fn open() -> anyhow::Result<Self>;
    pub fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation>;   // connected=false if not associated
    pub fn survey(&mut self, iface: &str) -> anyhow::Result<Vec<SurveyEntry>>;
    pub fn start_scan(&mut self, iface: &str) -> anyhow::Result<()>;         // EPERM => Err with clear message; a running scan (EBUSY) => Err, see `scan_runs_already`
    pub fn scan_results(&mut self, iface: &str) -> anyhow::Result<Vec<ScanBss>>;
}
pub fn channel_load(prev: &SurveyEntry, cur: &SurveyEntry, iface: &str) -> Option<ChannelLoad>; // handles counter reset; no RX, TX, second half or own network counter => that share is None, never 0
// crates/lw-sense/src/wifi/radio_facts.rs — more fields of the same station answer (task 0685, collect only).
// A field is absent when the driver does not give it or its attribute is bad; the other fields stay. A 0 is stored as
// 0, except where the kernel says 0 for "no value": airtime, DTIM period, signal. Counters start again at a new
// association; `tx_packets` and `rx_packets` have 32 bits and wrap. brcmfmac gives no `tx_bytes` and no `rx_bytes`.
// "Not read" is the `reader_state` of the station or the survey. A guest and an evidence bundle get no new
// total. The class counts are absent for one of three causes. Not given: no counts, or no `tx_packets` to compare them
// with. Too few frames to know: `tx_packets` is below `MIN_FRAMES_TO_JUDGE_CLASSES` (a new association, its wrap). Sent
// past the per-class count (transmit offload): their sum is far below `tx_packets` (`MAX_FRAMES_PER_CLASS_FRAME`).
// Limit: with such a driver the first lines after an association can, rarely, have class counts that are too low, also 0.
// A reader compares with later lines of the same association: if they have no counts, the first ones are not used.
// freq_to_channel (2.4, 5, 6 GHz) lives in crates/lw-model; wifi imports it from there, no re-export.

// crates/lw-speed/src/lib.rs — plain HTTP/1.1 GET over a TCP socket bound to the interface; counts body bytes,
// stops at max_bytes, duration or timeout; handles Content-Length, chunked, redirects (max 3, http only),
// non-200 => err, a web page => err `html_page`. Tries urls in order until one gives a result.
// `SpeedResult.tcp` (task 0642, Linux): the counters of the kernel, also after the time limit or a server error.
// None = not read, no body came, or a refused answer (`html_page`, `bad_chunk`); the rest of the result is the same. A guest never gets it.
pub struct Opts { pub max_bytes: u64, pub timeout: Duration, pub duration: Duration, pub warmup: Duration }
pub async fn download(iface: &str, urls: &[String], opts: &Opts) -> SpeedResult;
```

The config check `Config::validate_target_family` (`crates/lw-config/src/config/validate.rs`)
refuses an IPv6 address in `targets.gateway`, `isp_hop`, `internet` and `dns_servers`, so these
probes get IPv4 targets from the config. `targets.tcp` may hold both families.

## Agent B: storage, site layout, web (`crates/lw-store/src/`, `crates/lw-site/src/lib.rs`, `crates/lw-web/src/`)

```rust
// crates/lw-store/src/ — JSONL writer. Single task owns all files.
pub struct StoreHandle { /* private queue; each record stamped at `send` */ }
/// Creates/opens <data_dir>/<session>/, takes an exclusive lock (<data_dir>/.lock, fail if held),
/// writes meta.json, continues `seq` after the last valid line of existing files,
/// truncates a partial last line (crash recovery), returns the gap since the previous run of
/// this session stopped (absent when a clock step made it false, task 0827): since the later of its
/// heartbeat file and the line with the highest seq of its stream files (a heartbeat comes only every heartbeat_s; task 0331). `None` for a new session.
/// `synced`: true while a time daemon proves a clock sync. Each retention pass calls it (NTP often
/// syncs after the open); it has no default, and a value read once at open is wrong.
pub async fn open(data_dir: &Path, meta: SessionMeta, cfg: &model::Storage, sink: impl Sink, synced: SyncCheck)
    -> anyhow::Result<(StoreHandle, OpenInfo)>;
pub type SyncCheck = Arc<dyn Fn() -> bool + Send + Sync>;
/// What the writer tells the live view. `Live` (crate lw-live) implements it; `()` ignores all.
pub trait Sink { fn written(&self, env: Arc<Envelope>); fn dropped_total(&self, total: u64); }
pub struct OpenInfo { pub gap_s: Option<f64>, pub prev_boot_id: Option<String>, pub next_seq: u64 }
impl StoreHandle {
    /// Never blocks: try_send; on full queue count drops and emit Event::DroppedRecords later.
    pub fn send(&self, rec: Record);
    /// Flush, fsync, write summary.json (the store sets its `dropped_records`), close. Called on shutdown.
    pub async fn close(self, summary: serde_json::Value) -> anyhow::Result<()>;
}
// File layout per session dir:
//   meta.json, <stream>-YYYYMMDD.jsonl (UTC day; streams: samples, events, wifi, speed),
//   previous days gzip-compressed (<name>.jsonl.gz) in background, heartbeat (atomic rename),
//   summary.json. The .jsonl goes only after the new .gz was read back whole with each line of the
//   .jsonl and of an older .gz of that day (task 0802).
// Each line = serde_json of model::Envelope. Writer assigns seq; ts and mono_ns are stamped at
//   StoreHandle::send (the sender's time, not the later write; task 0287). The writer's own events
//   take the stamp of the first record of the batch in work, or the start of the periodic work,
//   so each file stays in time order.
// Also: give every Envelope to the Sink. `Live` broadcasts it on live.feed and keeps the live.events
//   ring (EVENTS_KEPT) for Event records.
// Disk pressure: statvfs; < min_free => drop samples (keep events), emit DiskPressure once per mode change;
//   < critical => write no record; hold the DiskPressure `stopped` event in memory with its own time and seq.
//   Space is back => write the held event, the DiskPressure event of the new mode, then one DroppedRecords with
//   the count of skipped records (also the samples skipped below min_free). Close => try to write the held event
//   and the count, also below critical. A crash in the window loses both (docs/LIMITS.md).
// fsync every cfg.fsync_s. IO errors: retry with backoff, never panic, count drops.

pub mod read {
    /// Iterate envelopes of a stream in a session dir across days (.jsonl and .jsonl.gz),
    /// skipping malformed lines (count them). Used by web history and `report`.
    pub fn iter(session_dir: &Path, stream: Stream) -> impl Iterator<Item = Envelope>;
    pub fn sessions(data_dir: &Path) -> Vec<(PathBuf, SessionMeta)>;
}

// crates/lw-site/src/lib.rs — optional site model (no hard-coded buildings/rooms).
// TOML: unit types (reusable layouts in metres, rooms as polygons/rects, walls with materials,
// doors with swing/kind, fixed areas, named points), buildings with units (type, floor, label),
// vertical neighbor resolution (above/below), and measurement [[plan]] entries.
// Point id = "<building>/<unit>/<point>", e.g. "B1/F2/R3"; a room id doubles as a point at its centroid.
pub struct Site { ... }
impl Site {
    pub fn load(path: &Path) -> anyhow::Result<Site>;   // validation with clear errors
    pub fn point(&self, id: &str) -> Option<ResolvedPoint>;
    pub fn estimate_rf(&self, target_point_id: &str) -> Option<RfPathEstimate>;
}
// examples/site.toml: a small fictional layout (two blocks, explicit right/left unit types, walls/doors);
// real site files stay outside the repository.

// crates/lw-web/src/ — axum 0.8 server, static UI embedded with include_str! (no CDN, strict CSP, works offline).
pub async fn serve(listen: SocketAddr, live: Live, data_dir: PathBuf, site: Option<Arc<Site>>,
                   token: Option<String>, control: Option<ControlHandle>,
                   shutdown: impl Future<Output = ()> + Send + 'static) -> anyhow::Result<()>;
pub async fn bind(listen: SocketAddr) -> anyhow::Result<TcpListener>;
pub async fn serve_on_with_opts(listener: TcpListener, ..., opts: WebRouterOpts, shutdown: ...) -> anyhow::Result<()>;
// The binary starts the server (src/cli/wire.rs) as the `Frontend` of `run`; `run` imports no web.
// API (JSON / downloads):
//   GET  /api/status, /api/minutes?iface=&hours=|minutes=&session=, /api/events?limit=,
//        /api/speed, /api/scan, /api/site, /api/plan, /api/sessions, /api/report?session=,
//        /api/report/export?session=&format=md|json, /api/compare?sessions=...&tolerance_s=&format=json|md,
//        /api/support-report?sessions=&audience=&lang=&redact=&format=&tolerance_s=,
//        /api/sessions/{id}/summary, /api/sessions/{id}/events, /api/live (SSE),
//        /api/control, /api/router/audit, /api/advice,
//        /api/limits, /api/stats, /api/sessions/{id}/evidence, /api/sessions/{id}/evidence/{key},
//        /api/pair, /api/credentials, /api/home, /api/level, /api/marks
//        A reader that is not the owner (task 0840) gets neutral place ids (building-1/unit-1/room-2,
//        place-1), no label, and session ids <UTC stamp>, or <UTC stamp>.<16 hex> when two or more
//        sessions have this stamp (a random key of the process: the id can end at a restart). These
//        routes accept only those ids from it. The one mapping: crates/lw-web/src/api/guest_names.rs. A new handler makes a
//        `Reader` first.
//   POST /api/control/session, /api/control/cancel, /api/router/probe, /api/router/cve
//        (POST mutations require [web] token + SameOrigin + application/json + rate limit)
//   POST /api/pair/approve, /api/pair/match, /api/pair/reject, /api/credentials/revoke, /api/home,
//        /api/host/link, /api/start-check, /api/level, /api/mark
//        (who may call and the limits differ by route: each handler has its own checks)
// UI: 4-tab layout (Now, Sessions, Map, Diagnostics), dark/light auto theme, extensible i18n (EN/UK), interactive tooltips.
// Web bind failure (port in use) => log error, monitor keeps running.
```

## Extensions: router telemetry, LAN sweep, router audit, CVE lookup, advisor & alerts

```rust
// crates/lw-router/src/lib.rs — read-only UPnP IGDv1/IGDv2 SOAP poller (SSDP gateway-only or explicit URL).
pub struct Poller { /* ... */ }
pub fn parse_http_url(url: &str) -> anyhow::Result<HttpUrl>;
pub fn ssdp_location(resp: &str, gateway: Ipv4Addr) -> Option<String>;
pub fn parse_igd_xml(xml: &str, base: &HttpUrl) -> IgdEndpoints;
pub fn counter_delta(prev: u64, cur: u64, dt_s: f64, max_rate: f64) -> CounterDelta;

// crates/lw-sense/src/lan.rs — privacy-preserving LAN device count (/22..=/30, counts only; hashed MACs in RAM).
pub async fn count(...) -> LanCount;
pub struct DeviceCounter { /* salted HashSet<u64>, MAX_SEEN = 4096 */ }

// crates/lw-router/src/audit.rs (feature `router-audit`) — modular read-only adapters (upnp, snmp + IF-MIB, tr064, openwrt, mikrotik, http) + port check.
// The result types (RouterAudit, PortCheck, CveLookupResponse, CveItem) are in crates/lw-router/src/types.rs and exist in every build.
pub fn validate_local_host(raw: &str) -> anyhow::Result<Ipv4Addr>; // private/loopback/link-local only
pub async fn probe_gateway_ports(gw: Ipv4Addr) -> Vec<PortCheck>;
pub async fn run_probe(gw: Ipv4Addr, gw_mac: Option<String>, req: &RouterProbeRequest, upnp_url: Option<&str>) -> RouterAudit;

// crates/lw-router/src/cve.rs (feature `cve`) — on-demand TLS lookup (`rustls` with `ring`) (CIRCL -> NIST NVD 2.0 + CISA KEV + offline bundle), CPE normalization, 24 h cache.
pub fn normalize_device_query(vendor: Option<&str>, model: &str) -> (Option<String>, String);
pub fn version_lt(a: &str, b: &str) -> Option<bool>;
pub async fn lookup_cves(data_dir: &Path, req: &CveLookupRequest, nvd_api_key: Option<&str>) -> anyhow::Result<CveLookupResponse>;

// crates/lw-router/src/advice.rs — rule-based Wi-Fi, security, router & observer health recommendations.
pub fn evaluate(snap: &LiveSnapshot, audit: Option<&RouterAudit>) -> AdviceResponse;

// crates/lw-notify/ (feature `alerts`: `on.rs`) — optional non-blocking HTTP/HTTPS ntfy alert
// dispatcher with cooldown. No generic JSON webhook (owner 2026-12-08): the body is plain text.
// Privacy rule (task 0456): a push can go to a public ntfy server, so `build_http_request` redacts
// every alert (`redact.rs`): a MAC address reads `<mac>`, a non-public IPv4 address (RFC 1918,
// loopback, link-local, CGNAT, documentation) reads `<private address>`; a public address stays.
// The detector code, severity, interface and role words stay. The full text stays in the local
// record and the web UI. A non-ASCII title goes as RFC 2047 base64 words (`title.rs`); the
// header has at most 256 bytes after encoding (`limits.rs`). Task 0459: the `evil_twin` push says
// "our network", never the SSID; a non-public IPv6 address (loopback, link-local, ULA, 2001:db8::/32,
// a global address in a /64 prefix of this host from `/proc/net/if_inet6`, an IPv4-mapped address
// of a non-public IPv4) reads `<private address>` (`redact_v6.rs`); a public IPv6 address stays.
pub struct AlertMsg { pub key: String, pub title: String, pub body: String, pub urgent: bool }
pub struct Notifier; // send(&self, AlertMsg): never blocks
pub fn channel() -> (Notifier, mpsc::Receiver<AlertMsg>);
pub async fn run_loop(cfg: Alerts, rx: mpsc::Receiver<AlertMsg>, shutdown: watch::Receiver<bool>);
// Without the feature, `off.rs` has the same names: `channel()` returns (Notifier, ()), `send` drops
// the message, and `run_loop(cfg, (), shutdown)` only warns that no alert is sent.
// crates/lw-tls/ (built when `cve` or `alerts` is on) — the shared TLS client.
// config::parse_webhook_url validates the URL in every build, so [alerts] never fails to load.
```

## Crates without a contract above

One line each. The code and its doc comments are the contract.

- `lw-model`: shared types: on-disk records, message codes (`Msg`), small pure helpers.
  `net::mac_octets` is the only rule for "this MAC names a router or an access point". The placeholder of macOS, all zero,
  a group address and an empty text are missing: never "the same", never "another one". Do not compare or hash the text of a MAC.
- `lw-core`: the pure core: `classify`, `analyze` (`Analyzer`), `verdict::headline`, `compare`.
  `home_network::HomeView`: is a path or a request at home, and may everyone get full access (docs/design/home-mode.md §6).
  Read the facts first and the boot clock after them. An unknown fact never gives access. `HomeView::everyone` is the only
  place of E1-E7; it gives the first rule that says no, and the route last. `HomeView::set_up` is
  what "turn on" would save now, or the `Blocker` of each path; it is stricter than the state of a path.
  One path names a layer only with the gateway evidence of its episode; live and offline use
  `classify::verdict_of`, and every one-path layer says that the router is not excluded (ADR 0010).
  The headline words of every language live in `verdict::text`; the outage alert text comes from
  `verdict::live_only` and `verdict::alert_text` (task 0420), never from a report in the tick.
- `lw-config`: the TOML config file, its defaults, validation and the readiness risk codes. Also the two files that only
  the service writes, `guests` (`web-guests.toml`) and `home` (`web-home.toml`): mode 0600, one atomic write
  (`service_file`), and no error text with a value from a file.
- `lw-live`: the live state (`Live`) and minute buckets; the store's `Sink`. `LiveSnapshot::home` holds the facts of home
  mode (task 0570): one pass of `security_loop` writes all of them, with the boot-clock time from before the pass. They
  have SSIDs and MACs, so they are never serialised, and `Debug` does not show them.
- `lw-session`: `load(dir, &LoadOpts)` and `LiveSession`: the one path from a session folder to results.
  `access` lists the session folders and tells "missing" from "permission denied" (task 0524).
- `lw-run`: `run(cfg, RunOpts, frontend)`: live measurement and session control.
  `mark_intake`: the CLI writes `<data dir>/marks/in/<name>.json`; the service takes the file and
  writes `<name>.result` beside it (task 0524, internal). The CLI deletes the result; the service
  deletes one that nobody took in 60 s. An older service writes no result, and an unknown result
  kind reads as unknown: the CLI then claims no mark.
  `Sample.overrun`: the measuring host was late in this tick (rule: `classify/limits.rs` `OVERRUN_PERIODS`).
  The live verdict holds over it, and the analysis never counts it as a network stall, degraded
  time or an RTT of a percentile. Sessions of older versions flag only the late start.
  `ProbeResult.host_ms` and `MultiResult.host_ms` (tasks 0641, 0642): see `probe/icmp.rs` and `probe/tcp.rs` below. Collected only: nothing
  reads them yet. Of several targets it is median(RTT) - median(RTT - host part), and absent when one
  answered probe has none. Absent (also in each older session): "not measured".
  DNS (task 0224): each path asks one server per DNS slot, the classes in turn: router (the
  gateway, when it answers on port 53), provider (lease or system resolvers), public
  (`[targets] dns_servers`, default `1.1.1.1`, `9.9.9.9`). `Sample.dns_class`, `dns_answer` and
  `dns_used` record it; `ProbeResult.server` the server (older sessions: none of them). Only a
  used server (provider, or a router that the lease names) makes `dns_down`; the others are for
  comparison and pick the DNS cause (`analyze::attribution` `dns_cause`).
- `lw-check`: preflight (`check`, `deep`, `calibrate`) and `readiness::assess`.
- `lw-support-report`: `build_pack(&SupportInput, &SupportOpts)`, redaction and rendering ([SUPPORT-REPORT-DESIGN.md](SUPPORT-REPORT-DESIGN.md)).
- `lw-security`: `SecurityMonitor`: passive checks of gateway MAC, DHCP, scan results and DNS answers.
