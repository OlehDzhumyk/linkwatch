---
id: 0576
title: Full access for everyone on the home network, as a separate choice (service)
status: done
priority: p1
size: m
depends: 0571
branch: t3/task-0576
---

## Why

Owner 2026-12-21: at home, the owner can give full access to every device on the network without a code. It
is a separate choice, off by default. Here the home rule gives access, so each unknown fact means "no".
Spec: `docs/design/home-mode.md` §6 "Full access for everyone", §7. ADR 0021. The UI is 0572.

## Verify first

Write the answer in this file before the code. **Not tested**: a read of the kernel scan cache (`scan_results`,
no new scan) in the 5 s pass has an entry of the joined access point with its security, right after a join and with
`scan_s = 0`. If it has none, those hosts get no keyless access on Wi-Fi; do not weaken E3.

Also **not tested**: `RTM_GETROUTE` with the peer and the local address gives the interface of the answer, with a VPN that
uses policy routes too, as the service user. If not, stop and report; do not weaken E5.

### Answer (2026-12-22): from the source of Linux v6.12, not tested on a real host

The test on a real host is a box of task 0601. If a fact is wrong there, the code gives no access; it does not open.

**Scan cache.** The entry of the joined access point is there from the join on, also with `scan_s = 0`.

- `net/wireless/nl80211.c`, `nl80211_dump_scan`: it lists `rdev->bss_list` and starts no scan. `NL80211_CMD_GET_SCAN` has no admin flag.
- `nl80211_send_bss` writes `NL80211_BSS_STATUS_ASSOCIATED` only for the entry that is the current one of the link.
- `net/wireless/scan.c`: an entry ends after 30 s (`IEEE80211_SCAN_RESULT_EXPIRE`), but `__cfg80211_bss_expire` skips an entry
  that is held. The functions `cfg80211_mlme_assoc` and `__cfg80211_connect_result` (and the roam) hold the one of the connection.
- Wi-Fi 7 with more than one link: more than one entry has the mark, so the password is "not known" = no access (LIMITS).

**Route.** `RTM_GETROUTE` gives the interface of the answer, with the policy rules, for a user without rights.

- `net/ipv4/route.c`, `inet_rtm_getroute`: the lookup is `ip_route_output_key_hash_rcu`, with the addresses, the protocol, the ports and the user
  id of the question, so rules on these count. A rule on a packet mark does not: the question has no mark (LIMITS).
- `rt_fill_info`: the output attribute has the index of the interface; `RTA_GATEWAY` or `RTA_VIA` is there only when the route has a gateway.
- `net/core/rtnetlink.c`, `rtnetlink_rcv_msg`: only a request that is not a "get" needs `CAP_NET_ADMIN`.
- The test `the_kernel_answers_a_program_without_rights` asks the kernel of the CI container. It has no VPN and no policy route.

## Done when

- [x] The guard gives a request without a valid key the rights of the "everyone" column of §3 only if E1-E7 all hold. It sets no cookie and makes no key.
- [x] The web layer sets "everyone is on" in `Live`: at the start from `web-home.toml`, and at each change. A reload of the owner token with another fingerprint clears it. Only then `security_loop` reads the scan cache and fills the password fact of each Wi-Fi path. All facts come from `Live`, but the route back to the peer (E5): a function that the binary gives to the web layer asks the kernel. `lw-web` imports no `lw-sense`. Only the scan entry marked as associated counts.
- [x] D1-D15 of §6 hold at the route level. For two paths in one subnet, the cable address and the Wi-Fi address give the same answer.
- [x] Each request is judged again. An open live stream without a key ends within 1 s after the choice or the path no longer holds.
- [x] A stale cookie does not count as a wrong token while E1-E7 hold. A wrong Bearer or `?token=` counts as today and gets no keyless access.
- [x] `/pair`, `/api/pair*` and `/api/credentials*` give 403 to a request without a key.
- [x] Only a host request turns the choice on; each owner role, also without a key, turns it off. Home mode off, a new router, "Revoke all" and `web token --new` end it.
- [x] `sudo linkwatch web home everyone on` (asks for `yes`; `--yes`) and `everyone off` work. `web home` and `linkwatch check` say when it is on.
- [x] `web home on` with the same router ends "everyone" too (a new record has no `everyone_for`). The command and the answer say it before and after the "yes". The page: task 0572.
- [x] When the owner token changes, the service removes `everyone_for` from the file. Reason: with the tokens A, B, A the old fingerprint counts again.
- [x] The handlers of keys, revoke and pairing refuse the way in `everyone` explicitly, not only by the guard. The answer sets no cookie and renews no key.
- [x] An open live stream without a cookie ends when the state stops, not only when a key ends.
- [x] A caller without a cookie gets the `Host` check (E6) for each method and the `Origin` check (E7) for each POST. Today `origin_refused` asks only for a cookie.
- [x] "Revoke all" that ends the keys but cannot end "everyone" says both in the UI. The log has the line of the revoke too (today the error comes before it).
- [x] The route lookup (E5) runs outside every lock and off the async threads.
- [x] INSTALL, LIMITS and CHANGELOG name the limits: each device, a revoked one too; a proxy on another LAN device.

## How to check

Rejects: with the choice on, a request without a key gets more than the sign-in page when one of E1-E7 is false; also a peer that is an own address of the host but not the local address, and a request to the cable address while the Wi-Fi in the same subnet has unknown security.

Route tests: one row for each of E1-E7 that is false alone; with GET, POST and `/api/live`. `Host: evil.example`
with an equal `Origin` is one row; no `Host`, an empty `Host` and `Host: :8080` are three. A proxy to loopback, to the LAN
address, and from one own address to the other are three rows. A route to the peer by another interface, and a failed lookup, are two.

Model: Opus (web auth).
