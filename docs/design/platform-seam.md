# Platform seam: Linux-only calls behind one line, compile check for macOS and Windows (task 0404)

Status: accepted by the owner, 2026-12-22, and built (tasks 0583 to 0591, 0612). Base: 47ce7e8a; every `file:line` is at that commit.
Section 4 (the seam rule) and section 9 (left for the platform tasks) are still the contract. The other sections are history.
Tasks: 0583-0591 (section 7). Folds in 0543. Kind of all tasks: refactor, no golden change.
Dropped task ids in this file: 0407 is now 0678 and 0679; 0408 is now 0680 and 0681.

## 1. Result in short

1. One edge blocks most of the workspace: `lw-store` -> `lw-sense` (`crates/lw-store/Cargo.toml:16`). It
   pulls `netlink-sys` in, and `netlink-sys` 0.8.8 does not compile on macOS.
2. Cut that edge and make 3 files of `lw-store` portable. Then 12 of the 17 crates of
   today compile for both targets: model, core, config, site, security, tls, notify, store, live, router,
   session, support-report. With the new crate `lw-clock` (section 5), **stage A** is 13 of 18 crates.
3. The other crates (sense, speed, run, check, web) and the binary need the seam inside `lw-sense` and
   small changes in `lw-run`, `lw-check` and `src/` (**stage B**).
4. A signal that the platform does not give is unknown. It is never 0, "off" or good (task 0405).

A compiled binary is not an observer. The macOS and Windows sources are tasks 0407 and 0408.

## 2. Evidence

`cargo check` of library and binary code, Rust 1.100.1, on a Mac, in a throw-away copy with stubs.
"Stubs" means: the Linux call was cut out, to find the next error. Nothing was run against a network.

| Code | macOS | Windows |
|---|---|---|
| Base: model, core, config, site, security, tls, notify | pass | pass |
| Base: `lw-sense` and all crates above it | fail in `netlink-sys` | not run |
| Edge cut: store, live, router, session, support-report | pass, no warning | 6 errors, only in `lw-store` (section 3.2) |
| Same, `lw-store` changed | pass | pass |
| `lw-sense` with stubs, speed, web | pass | pass |
| `lw-run` | pass | `sd-notify` fails, then 14 errors (section 3.4) |
| `lw-check` | pass | 1 line: `crates/lw-check/src/net.rs:54` |
| Binary `linkwatch` | pass | 13 errors in 2 files (section 3.5) |

The table is from before task 0495. Since then `lw-tls` uses `ring` (ADR 0019), and `ring` compiles C also in
`cargo check`. Without the SDK of the target, `cargo check -p lw-tls` fails: on the Linux CI image for both targets,
on a Mac for `x86_64-pc-windows-msvc`. So the check in CI leaves out `lw-tls` and the features `cve` and `alerts`
(section 6). All other code has no `ring` in its tree.

## 3. Where the Linux-only calls are

"Fails" means a compile error. "Silent" means that it compiles and gives a wrong or empty result: the
compile check cannot find these rows, so the review must.

### 3.1 Dependencies

| Crate | Dependency | Change |
|---|---|---|
| `lw-sense` | `netlink-sys` (`crates/lw-sense/Cargo.toml:18`) | Linux target dependency |
| `lw-sense` | `libc`, `sdjournal`, `nix`, `socket2`, `zbus` (`crates/lw-sense/Cargo.toml:16-30`) | they compile on both targets; stay |
| `lw-store` | `lw-sense` (`crates/lw-store/Cargo.toml:16`) | removed (section 5) |
| `lw-store` | `nix` (`crates/lw-store/Cargo.toml:17`) | `cfg(unix)` target dependency |
| `lw-run` | `sd-notify` (`crates/lw-run/Cargo.toml:25`) | Linux target dependency |
| `lw-check` | `nix` (`crates/lw-check/Cargo.toml:19`) | Linux target dependency: its one use is the ping group check |

### 3.2 Crates of stage A

| Place | Call | Effect on another OS |
|---|---|---|
| `crates/lw-store/src/lib.rs:50`, `crates/lw-store/src/retention/mod.rs:86` | `lw_sense::clock` | fails; section 5 |
| `crates/lw-store/src/retention/sync.rs:15-19` | chrony and timesyncd check | fails; section 5 |
| `crates/lw-store/src/addr_salt.rs:11` (used at `:29`) | file mode | Windows fails |
| `crates/lw-store/src/addr_salt.rs:45` | `/dev/urandom` | Windows silent: error at run time |
| `crates/lw-store/src/disk.rs:10` | `statvfs` | Windows fails |
| `crates/lw-store/src/evidence/mod.rs:135-140` | directory mode | Windows fails |
| `crates/lw-store/src/lib.rs:198` | `/proc` boot id | silent: `"unknown"` |
| `crates/lw-notify/src/local_prefixes.rs:10` | `/proc/net/if_inet6` | **silent: no own prefix, so a push can show a home address** |
| `crates/lw-config/src/credentials.rs:135` | `cfg(unix)` mode and owner check | **silent: no check of the token file on Windows** |
| `crates/lw-config/src/credentials.rs:301-312`, `crates/lw-config/src/guests.rs:198-200`, `:229-234` | `cfg(unix)` file mode | silent on Windows: default rights |
| `crates/lw-config/src/credentials.rs:10`, `crates/lw-config/src/config.rs:259`, `crates/lw-config/src/evidence.rs:25` | default Linux paths | silent: wrong place |
| `crates/lw-support-report/src/redact/paths.rs:9` | list of path prefixes | silent: no Windows user path in the list |

### 3.3 `lw-sense`

| Source | Place | Call |
|---|---|---|
| Wi-Fi | `crates/lw-sense/src/wifi/netlink.rs:199-331`; `crates/lw-sense/src/wifi/mod.rs:152-156`, `:185` | generic netlink socket; errno; interface index |
| Link events | `crates/lw-sense/src/rtnl_events/socket.rs:9-83` | rtnetlink socket |
| Kernel events | `crates/lw-sense/src/sentinels/socket.rs:8-27` | uevent socket |
| Bind to interface | `crates/lw-sense/src/probe/icmp.rs:200`, `icmp6.rs:74`, `dns.rs:149`, `dns6.rs:71`, `stun.rs:101`, `tcp.rs:40`, `tcp6.rs:84` (same folder) | `SO_BINDTODEVICE` |
| Trace and path MTU | `crates/lw-sense/src/probe/icmp.rs:116-192`, `:274-285` | `IP_MTU_DISCOVER`, `IP_RECVERR`, `MSG_ERRQUEUE` |
| Error codes | `crates/lw-sense/src/probe/mod.rs:253-259`, `crates/lw-sense/src/probe/tcp6.rs:36`, `:99`, `crates/lw-sense/src/probe/v6.rs:130`, `crates/lw-sense/src/sentinels/tunnel.rs:79` | POSIX errno (Windows gives WSA codes) |
| Addresses | `crates/lw-sense/src/link.rs:199`, `crates/lw-sense/src/sentinels/tunnel.rs:88-92` | `getifaddrs` |
| Link state | `crates/lw-sense/src/link.rs:18`, `:33`, `:39`, `:78`, `:85`, `:105`, `:226`, `:304`, `:311`; `crates/lw-sense/src/link/ipv6.rs:22-23` | `/sys`, `/proc`, `/run` |
| Host | `crates/lw-sense/src/host.rs:15`, `:105`, `:115`, `:143-144`, `:241`, `:251-252`, `:261`; `crates/lw-sense/src/host/mem_total.rs:5`; `crates/lw-sense/src/reset_watch.rs:50` | `/proc`, `/sys`, `/etc` |
| Clock | `crates/lw-sense/src/clock.rs:5-21`; `crates/lw-sense/src/host/clock.rs:8-14` | `clock_gettime`; time daemon markers in `/run` |
| LAN, DNS servers | `crates/lw-sense/src/lan.rs:127`; `crates/lw-sense/src/resolvers.rs:32`, `:109`; `crates/lw-sense/src/resolvers6.rs:18-19` | `/proc/net/arp`, systemd files |
| Journal | `crates/lw-sense/src/journal.rs:48`, `crates/lw-sense/src/journal/reader.rs:9` | journal files |
| Counters | `crates/lw-sense/src/counters.rs:25-39`, `crates/lw-sense/src/run_counters.rs:55`, `crates/lw-sense/src/run_counters/link.rs:44`, `crates/lw-sense/src/run_counters/host.rs:29-36` | `/sys`, `/proc` below a root path |
| Sentinels | `crates/lw-sense/src/sentinels.rs:50`, `:118`; `crates/lw-sense/src/sentinels/cpu.rs:33`, `crates/lw-sense/src/sentinels/pcie.rs:17-18`, `crates/lw-sense/src/sentinels/power.rs:10`, `crates/lw-sense/src/sentinels/rfkill.rs:20`, `crates/lw-sense/src/sentinels/listener.rs:58` | `/sys` below a root path |
| Power, tunnels, tethering | `crates/lw-sense/src/power.rs:10`, `crates/lw-sense/src/tunnel.rs:18`, `:26`, `crates/lw-sense/src/link/tether.rs:42` | `/sys` |
| DHCP lease | `crates/lw-sense/src/lease/find.rs:33-36` | `/run`, `/var/lib` |
| Journal devices | `crates/lw-sense/src/journal/devices.rs:36-40` | `/sys` |
| Managers | `crates/lw-sense/src/managers/mod.rs:11`, `:19`, `:62`, `:104`; `crates/lw-sense/src/managers/parse.rs:9-10` | D-Bus; interface name |

Silent rows here: `crates/lw-sense/src/link/ipv6.rs:22` gives "no IPv6" for a missing file, and
`clock_synced_of` in `crates/lw-sense/src/host/clock.rs:104-118` gives "not in sync" when it finds no
daemon. The clock must be unknown there
(0588). "No IPv6" cannot be said as unknown in the type of today: section 4, "Shapes with no unknown".
`crates/lw-sense/src/run_counters/host.rs:29-30` and `crates/lw-sense/src/sentinels/cpu.rs:33` turn a missing
file into empty text or an empty list; task 0405 decides how this is unknown.

`crates/lw-speed/src/lib.rs:140` uses `bound_socket` of `lw-sense`. It has no Linux call of its own.

### 3.4 `lw-run`

| Place | Call | Effect on another OS |
|---|---|---|
| `crates/lw-run/src/session_run.rs:41`, `:100`, `:115`; `crates/lw-run/src/background.rs:151` | `sd_notify` | Windows fails |
| `crates/lw-run/src/lib.rs:403` | Unix signals | Windows fails |
| `crates/lw-run/src/mark_intake.rs:169-187` | mode, group | Windows fails |
| `crates/lw-run/src/level_task.rs:238-246` | mode, `fchown` | Windows fails |
| `crates/lw-run/src/level_task/cache.rs:89-91` | inode in a cache key | Windows fails |
| `crates/lw-run/src/lib.rs:220`, `:224-225` | `/proc` boot id, host name | silent: `"unknown"`, no name |
| `crates/lw-run/src/journal_task.rs:42`, `crates/lw-run/src/lease_task.rs:28`, `crates/lw-run/src/level_task.rs:216`, `crates/lw-run/src/counters_task.rs:22`, `crates/lw-run/src/wifi_tasks.rs:144` | give the root `/` (or the system default) to readers of `lw-sense` | silent: nothing found |
| `crates/lw-run/src/hot_add.rs:66`, `crates/lw-run/src/ifaces.rs:7` | use `link::SYS_NET` as the root of the interface list | silent: no interface |

### 3.5 `lw-check`, `lw-web`, binary

| Place | Call | Effect on another OS |
|---|---|---|
| `crates/lw-check/src/net.rs:53-54` | ping group range, uid, gid | Windows fails |
| `crates/lw-check/src/lib.rs:93`, `crates/lw-check/src/preflight_target.rs:16`; `crates/lw-check/src/host.rs:37`, `:65`, `:117-134`, `:195`, `:216`, `:229`, `:254-258`, `:289` | `/proc`, `/sys`, `/etc`, `/run` below a root path | silent: empty; task 0409 |
| `crates/lw-check/src/preflight_net.rs:180-181`, `crates/lw-check/src/web_access.rs:133-151`, `crates/lw-check/src/deep.rs:31`, `crates/lw-check/src/calibrate.rs:45` | `/proc`, `/sys`, `/etc/group` | silent: empty; task 0409 |
| `crates/lw-check/src/preflight_local.rs:35-36` | time daemon and chrony | silent: "not in sync" text; task 0409 |
| `crates/lw-check/src/web_token.rs:44` | default Linux path | silent; task 0409 |
| `crates/lw-web/src/token.rs:169-174` | `cfg(unix)` file stamp, has another branch | works, weaker stamp |
| `src/journal_log.rs:29-33` | device and inode of stdout | Windows fails |
| `src/cli/level.rs:215-218`, `:228-234` | mode, `chown` | Windows fails |
| `src/cli/level.rs:14` | default Linux path | silent; task 0408 |

## 4. The seam

**A Linux module** is a file with `#[cfg(target_os = "linux")]` on its `mod` line. Next to it is a file for
the other systems with the same function signatures. The compile check of the two targets proves that the
signatures are the same. Parsers stay portable, so their tests run on each OS.

| Kind | Seam | Where it lives |
|---|---|---|
| Event streams and probes | the trait that exists today; no new trait | `rtnl_events::Source` (`crates/lw-sense/src/rtnl_events.rs:46`), `sentinels::Source` (`crates/lw-sense/src/sentinels/listener.rs:24`), `Net6` (`crates/lw-sense/src/probe/v6.rs:35`), `TraceIo` (`crates/lw-sense/src/probe/trace.rs:46`), `PmtuIo` (`crates/lw-sense/src/probe/pmtu.rs:50`) |
| The same, at the caller | the trait that exists today | `ScanSource`, `ScanTrigger` (`crates/lw-run/src/scan_watch.rs:16`, `:27`), journal `Source` (`crates/lw-run/src/journal_task.rs:22`), `Echo4` (`crates/lw-run/src/tick/echo4.rs:12`), `Bus` (`crates/lw-run/src/managers_task.rs:46`), `Radio` (`crates/lw-check/src/preflight_wifi.rs:10`) |
| Wi-Fi socket | a pair of files for `GenlSocket` | `crates/lw-sense/src/wifi/` |
| Bind, error queue, errno table | pairs of files; the bind has two entry points, because `bound_socket` binds a tokio `TcpSocket` (`crates/lw-sense/src/probe/tcp.rs:37-42`) and the other probes a `socket2::Socket` | `crates/lw-sense/src/probe/` |
| One-shot reads (link, host, clock, LAN, resolvers) | pairs of files, free functions as today | next to each module of `lw-sense` |
| File mode and owner | `cfg(unix)` helper in the crate that writes the file | store, run, binary |

Why no trait for the one-shot reads: one binary has one OS, so the choice is made at compile time. A trait
would pass an object through every caller in `lw-run` and `lw-check` and would give no new test: the
parsers already take text, and several readers take a root path. This differs from the text of 0404 ("behind
a trait"): decision 1.

What a file for the other systems returns:

- A read that returns `Option` or `Result`: `None` or an error. A socket: an error.
- A bind: the existing code `bind_failed`. It is in `is_local_error`
  (`crates/lw-sense/src/probe/mod.rs:54-69`), so the probe is "not measured", never loss. Do not add a new
  code: a code that is not in that list counts as network loss.
- A probe never goes out without the bind. An unbound probe measures another path.

**Shapes with no unknown.** Some results cannot say "not read": `LinkState` with `present`, `up`, `carrier` and
the byte counts (`crates/lw-model/src/model.rs:51-70`), `Link6` (`crates/lw-model/src/model/ipv6_fields.rs:67-79`),
`IfaceRole` (`crates/lw-model/src/model.rs:31-35`), `Traffic` (`crates/lw-sense/src/counters.rs:16-21`) and the
readers that return a list (`crates/lw-sense/src/link.rs:104-109`). The first three are in `lw-model`, and
`LinkState` and `Link6` are in the session format, so a change is not a refactor. Task 0588 leaves these types and their
values as they are. Task 0405 decides unknown against absent for them, with the owner's yes. Until then such a
value on another OS is false ("the interface is absent"), so `run` must refuse to start there (0590). Tasks 0407
and 0408 remove the refusal; both depend on 0405.

## 5. The cut of `lw-store` -> `lw-sense`

1. New crate `lw-clock` in the layer `adapters`: `mono_ns`, `boot_ns` (moved from
   `crates/lw-sense/src/clock.rs:3-25`) and `boot_id`. The boot id has two copies today
   (`crates/lw-store/src/lib.rs:198`, `crates/lw-run/src/lib.rs:220`). `lw-model` cannot hold them: it is
   pure (`tests/layers.rs:30`). `lw_sense::clock` re-exports `lw-clock`, so no caller changes.
2. The sync check becomes an argument of `store::open` (`crates/lw-store/src/lib.rs:207`). The place for it
   exists: `Hooks.synced` (`crates/lw-store/src/retention/mod.rs:74`). The one production caller,
   `crates/lw-run/src/session_run.rs:252`, passes a callback:
   `Arc::new(|| lw_sense::host::clock_synced() == Some(true))`. The type stays `Arc<dyn Fn() -> bool + Send + Sync>`:
   the engine calls it on each pass (`crates/lw-store/src/retention/mod.rs:250`). A `bool` read once at open would
   stay false after a boot, because NTP syncs later, and the age deletion would stop for the whole run.
3. `crates/lw-store/src/retention/sync.rs` goes away. Its rule is a copy of `clock_synced_of`
   (`crates/lw-sense/src/host/clock.rs:109-118`); all 6 rows of its test give the same result there. Move
   each row that `lw-sense` does not have to the test there first.
4. The callback is a required argument and has no default. A default "not in sync" would stop the age deletion on
   Linux, and nothing would show it.

On Windows `lw-clock` uses `std::time::Instant` from the first call. This is not a boot clock. It is safe only
while the sync check is false there (no age deletion). Task 0408 must give a real boot clock first.

## 6. Compile check in CI

Built by tasks 0602, 0611 and 0612. The files are the source; this section gives only the parts and the reasons.
All but `scripts/check-portable.sh` are owner-only files (`gate_paths` in `.agent-kit.toml`).

| File | Part |
|---|---|
| `scripts/check-portable.sh` | the check of one target: which crates, which features |
| `.github/workflows/ci.yml` | job `portable`, one matrix row per target: installs the target, runs the check |
| `.github/workflows/ci.yml` | job `native`, one matrix row per runner (macOS, Windows): each crate, all features |
| `scripts/ci.sh` | after "clippy", one step per target. A missing target is a counted skip, or red with `CI_PORTABLE_REQUIRED` |
| `ci/Containerfile` | installs both targets and sets `CI_PORTABLE_REQUIRED=1` |

`scripts/check-portable.sh` holds no crate list. It runs `cargo check --locked --workspace --exclude lw-tls
--all-targets --no-default-features --target "$1"` two times: with named features, then with none. The first plan
was a crate list and a second run with `--all-features`. The script fails when the target is not installed. Do not
use `CI_TRAILERS_ON_HOST` in place of `CI_PORTABLE_REQUIRED`: `scripts/ci.sh --docker` also gives it to the local
Docker run, and that shared image has no such target.

- The script leaves out `lw-tls` and the code behind `cve` (`lw-router`, `lw-web`) and `alerts` (`lw-notify`,
  `lw-run`). They need `ring`, thus the SDK of the target. The job `native` (task 0612) checks them on macOS and
  Windows runners, with `--all-targets --all-features`. It is a type check too: no test run, no link.
- The job `native` runs only on GitHub, so after the push. The device CI does not see an error in that code before
  a merge. The check on Linux stays for the rest of the workspace.
- The job `native` restores the cargo registry cache of the job `test` and saves none. The archive holds paths
  relative to the workspace, so the job sets `CARGO_HOME` to `../../../.cargo` of the workspace.
- The job `native` took 109 s on Windows (2026-12-22). GitHub can have no free macOS runner: then it cancels the job
  after 15 minutes with "not acquired by Runner", and the run is red with no fault in the code. Start the job again.
- No cache for `target`: the check takes about 30 s per target on the fast CI host (task 0611).
- Test code is type-checked (`--all-targets`), not run.
  On Windows, tests of `lw-store` and `lw-session` use Unix modes and symlinks
  (`crates/lw-store/src/addr_salt_tests.rs:4`, `crates/lw-store/src/evidence/write_tests.rs:224`,
  `crates/lw-session/src/evidence_tests.rs:130`). Tasks 0407 and 0408 need real test runs on their OS.
- `deny.toml` has the two targets beside the 4 Linux ones (task 0591), with all features. No new licence, ignore or
  ban was necessary.

## 7. Task split

Order by id. Each task passes the full CI alone.

| Id | Task | Model | Depends | Owner-only file |
|---|---|---|---|---|
| 0583 | `lw-clock`; cut the store edge | Opus | - | no |
| 0584 | `lw-store` file calls | Sonnet | 0583 | no |
| 0585 | CI stage A, 13 crates | Sonnet | 0584 | **yes** |
| 0586 | `lw-sense`: the three netlink sockets | Opus | 0583 | no |
| 0587 | `lw-sense`: bind, error queue, error codes | Opus | 0586 | no |
| 0588 | `lw-sense`: one-shot reads | Opus | 0587 | no |
| 0589 | `lw-run`: service, signals, file owner | Sonnet | 0588 | no |
| 0590 | `lw-check` and the binary | Sonnet | 0589 | no |
| 0591 | CI stage B, whole workspace | Sonnet | 0585, 0590 | **yes** |

0584 and 0586 can run at the same time. 0586-0590 do not wait for the owner.

## 8. Risks to Linux behaviour

| Risk | Guard |
|---|---|
| Age deletion stops: the sync check is lost, or read once before NTP syncs | required callback (section 5); 0583 rejects a constant or a value read once, and has a test for a late sync |
| A probe leaves unbound and measures another path | 0587: bind stays before connect or send; a failed bind ends the probe |
| A local error becomes network loss | the Linux errno table does not change; its table test (`crates/lw-sense/src/probe/mod.rs:350-362`) stays as it is |
| `libc::E*` compiles on Windows but does not match WSA codes; "refused" would be a generic code | a separate Windows table; 0587 rejects one shared table |
| A file loses its mode or owner on Linux | 0584, 0589, 0590: mode tests stay unchanged; `fchown` stays on the open file (`crates/lw-run/src/level_task.rs:246`) |
| The systemd watchdog gets no signal, so the service restarts | 0589: all 4 calls stay; `crates/lw-run/src/tests/fs_e02_watchdog.rs` stays green, and one start on Linux under systemd |
| A Linux branch is dead because of a wrong `cfg` | review: each `cfg(not(target_os = "linux"))` has a Linux pair |
| Unused parsers on another OS fail `-D warnings` | one `cfg_attr(not(target_os = "linux"), expect(dead_code, reason = ...))` per crate, never on Linux |

## 9. Left for the platform tasks

- 0407 and 0408: own IPv6 prefixes before the first push (`crates/lw-notify/src/local_prefixes.rs:10`).
- 0408: protection of the token file (`crates/lw-config/src/credentials.rs:135`); without it, no web token.
- 0408: default paths, a boot clock, user paths in the redaction list.
- 0405: the session says which signals the platform gives.

## 10. Decisions for the owner

1. **Pairs of files instead of a trait for one-shot reads.** Recommended: yes (section 4).
2. **Wording of 0404.** "Every Linux-only call is inside a Linux module of `lw-sense` or `lw-check`" becomes:
   network, kernel and host reads there; file mode, owner, signals and `sd-notify` behind `cfg` in the crate
   that uses them. Recommended: yes. Moving file modes into `lw-sense` would bring the store edge back.
3. **CI edits.** Two patches to owner-only files, both on GitHub and in `scripts/ci.sh`. Recommended: yes,
   stage A soon after 0584, so the 13 crates cannot get a new Linux call.

Decided here, the owner may revert: the new crate `lw-clock` (the open choice of 0543).
