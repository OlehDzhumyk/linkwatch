---
id: 0601
title: "Load of linkwatch on a Raspberry Pi: measure first, then fix the confirmed groups"
status: blocked
priority: p2
size: l
depends: 0598
branch:
---

## Why

Blocked, 2026-12-25: it waits for a Raspberry Pi and an rpm host (owner).

The audit of 2026-12-20 (perf groups) and the release architecture review found these costs by reading. All the named code
is still on master (b841f044). No one measured the effect. A slow host makes late ticks, and a late tick is an observer fault.
The measurement needs a real Raspberry Pi with the 256 MB unit limit. The arm64 `.deb` also runs there for 7 days (step I12 of docs/design/installation.md).

## Done when

- [ ] Measurement first, no code: with a long session on the Pi, the numbers of idle, 4 open browsers, a report build and an evidence bundle are in this file: RSS peak, CPU, late ticks. Each box below then gets "fix" or "no effect, closed" with its number. RSS on the Pi also goes into `docs/ROADMAP.md` (arch review A f6).

Probes never blocked by web load
- [ ] `security_loop` does blocking netlink and file reads in async code (`crates/lw-run/src/background.rs:33-70`; two workers, `src/main.rs:252`) (f2).
- [ ] The web API holds the read lock of the live state while it serializes (`crates/lw-web/src/api/live.rs`) (f3).
- [ ] The live stream converts each event once per client (`crates/lw-web/src/api/live_stream.rs:33`) (f8; also f13, f15).

Memory and priority
- [ ] Two threads can build at the same time (web build and heavy queue), but ADR 0020 says one (f1).
- [ ] The gzip level of the stored day files (`crates/lw-store/src/compress.rs:53`, level 6) (f10).

Double and unbounded scans
- [ ] A capped read scans a stream two times (`crates/lw-session/src/cap.rs:30-33,169,214`) (f4).
- [ ] The evidence scans: `crates/lw-store/src/evidence/collect.rs:16,49` (f5), `crates/lw-session/src/evidence/marks/cache.rs:69-90` (f6), `crates/lw-store/src/recover.rs:169-179` (f9).
- [ ] Repeated passes over the episodes (`iface_report.rs:235`, `episodes.rs:298-303`, `context.rs:195` in `lw-core`) (f12).
- [ ] Measure the stages that compare each episode with each item: `context::lan_note` (LAN samples) first; then `shared_wan::add_shared_load` and `episode_notes` (speed tests), `episode_notes` and `facts` (router log lines), `context::gap_before` (named gaps), `iface_report::airtime_congestion_stalls` (stalls with busy values). The scaling test of 0175 does not see them.
- [ ] The daily index and the read marks have an age limit: nothing reads `daily_max_age_days` (`retention_cfg.rs:38`) (f14).
- [ ] `path_tick` (`crates/lw-run/src/summary.rs:43-53`) copies the interface name up to four times each tick (0297).
- [ ] Owned files: `crates/lw-run/src/background.rs`, `crates/lw-run/src/summary.rs`, `crates/lw-web/src/api/live.rs`, `crates/lw-web/src/api/live_stream.rs`, `crates/lw-store/src/compress.rs`, `crates/lw-session/src/**`, `crates/lw-store/src/evidence/collect.rs`, `crates/lw-store/src/recover.rs`, `crates/lw-core/src/analyze/**`, `docs/ROADMAP.md`, `CHANGELOG.md`, `tasks/0601-*.md`

The bounded RTT lists (f7) are task 0238. A lower thread priority needs a dependency: owner item in task 0516.
- [ ] On a real host with a running service: `mark` prints the recorded mark; `web token` lists the address of a real bridge (`br0` or `br-lan`) and no Docker network (from 0523, tested only with fakes).
- [ ] On a real host: `sudo -u linkwatch linkwatch evidence <key>`, `evidence <session>` and `analyze nope` in a home folder of mode 0700 give the result or the true reason (from 0604 and 0606, tested only with fakes). The changed code also compiles for macOS and Windows (from 0606).
- [ ] On one desktop (a person): the app menu entry **linkwatch** of the installed package opens the UI in the browser (from 0597, tasks 0526 and 0574; a container has no desktop).
- [ ] On a real host with "full access for everyone" on (from 0576; its "Verify first" has only the source of the kernel): right after a join, and with `scan_s = 0`, a phone gets in without a sign-in within about 5 s, so the scan cache has the joined access point with its security. As the service user, `RTM_GETROUTE` gives the interface of the answer, also with a VPN that uses policy routes: with a VPN route to the phone, it gets the sign-in page. If not, do not weaken E3 or E5 of `docs/design/home-mode.md`.
- [ ] On a real rpm computer (Fedora or Rocky Linux, x86_64, SELinux in enforcing mode): install the `.rpm` of a release, start the service, upgrade, reboot, remove it (from 0582, tested only in aarch64 containers).
- [ ] owner: one short manual run with NetworkManager on a real system bus (owner yes for the run): a full signal queue does not delay method replies to the 2 s timeout; result in this task (from 0534 f2).

## How to check

The numbers before and after, on the same Pi and the same session. The checks of AGENTS.md "Verifying". No golden change.
