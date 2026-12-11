---
id: 0440
title: install makes a web token in its own file, a device command shows and replaces it, new installs listen on the home network
status: done
priority: p1
size: m
depends: 0439
branch: t3/w31-0440
---

## Why

With a manual token and a loopback listen address a person cannot open the UI from a phone (owner approved 2026-12-08, before 1.0).

## Done when

- [x] Step 1: a short spec (Opus), owner yes before code. It states that the token file and cookie format can grow to named credentials without a break (see the access model design task).
- [x] The install makes a random token (128 bits or more) in a separate file 0640 root:linkwatch. An existing token stays. A token in the config has priority.
- [x] The install does not print the token (apt logs it). A device command shows and replaces it (name e.g. `sudo linkwatch web token`).
- [x] With the automatic token a new install listens on the home network. Without a token a person sees only the sign-in page. An upgrade does not change the listen address of an existing config.
- [x] The spec states the cost: plain HTTP, a device on the same network can capture the token.
- [x] Owned files: docs/design/**

## How to check

Set by the spec.

## Owner decisions (2026-12-08)

- Spec docs/design/web-token.md: approved.
- Q1: yes, `sudo linkwatch web token --qr` in 1.0 (check the QR crate size and licence first).
- Q2: an upgrade from 0.x makes no token file and keeps loopback (as the spec says).
- Q3: router DNS names through a `[web] hosts` list after 1.0.

## Round 2 additions (coordinator, 2026-12-08)

- `web token` checks that the UI answers on the shown address; when it does not, it says "port busy, change [web] listen" in place of the address.
- `check` does not warn about a web port that the running service holds (`crates/lw-check/src/preflight_local.rs:102`).
- From 0439: an open UI tab goes to the sign-in page after a token change; `menu.read_only` (locale EN, UK) and `packaging/linkwatch.toml` name the sign-in page, not `/?token=`.

## Rounds (coordinator, 2026-12-08; owner: device access first)

- Round 1: token file, token holder, listen resolution, check line (t3/w31-0440).
- Round 2a, parallel: UI 401 to sign-in, texts, packaging/linkwatch.toml comments, INSTALL, LIMITS, ADR 0014 (t3/w31-0440b).
- Round 2b, after round 1: `linkwatch web token` (`--new`, `--yes`, `--qr`, port answer check); postinst makes the file through `linkwatch web token --new --yes --quiet` (one writer of the format); postrm purge; check-deb; deploy/install.sh; `check` web port held by the service.
- From round 2a (2026-12-08), for round 2b: `GET /signin` uses `next` through `safe_next` and the language link keeps it; an open `/api/live` stream ends within 2 s of a token change (spec §6); old `?token=` texts in README.md, docs/FEATURES.md, docs/DEPLOYMENT-SCENARIOS.md, docs/UI-DESIGN.md; a menu text for the no-token case; `deploy/install.sh` copies a missing `deploy/linkwatch.toml` (check).

## Round 1 state table (token file, written before the code)

Source: [docs/design/web-token.md](../../docs/design/web-token.md) §2-§4, §8. "Locked" = a token is
required but none is known: everyone gets the sign-in page, no token matches, control is off.

| Case | Token used by the web | Listen (absent `listen`) | `check` |
|---|---|---|---|
| No config token, no file (0.x config) | none: as today (open on loopback) | `127.0.0.1:8080` | no line |
| No config token, good file | the file token | `0.0.0.0:8080` | `OK web token` (path, no secret) |
| No config token, bad file at start (format, `version = 2`, unknown key, mode, unreadable) | locked; one warning | `127.0.0.1:8080` | `FAIL web token` + `fix:` |
| Config token set (with or without a file) | the config token; the file is not read | `127.0.0.1:8080` | no line (as today) |
| `listen` set (IPv4 or IPv6, any source) | as the rows above | `listen` (as today) | as the rows above |
| File appears after start (no file at start) | the file token from the next recheck; never open again | unchanged until restart | – |
| File replaced (`--new`) while running | the new token within the recheck (2 s); old cookie: "no longer works" page | unchanged | – |
| File replaced twice within one recheck interval, same size | the stamp is (inode, size, mtime, ctime): the next recheck reads the last content | unchanged | – |
| Bad file after a good one | the last good token; one warning per change | unchanged | – |
| File deleted while running | the last good token (never open); one warning | unchanged | – |
| File mode 0644 (other users can read it) | bad file (rows above) | as a bad file | `FAIL` with `chmod 0640` |

A bad file never stops the measurement: the web server starts in every row. No log line, error,
`check` line or response holds the secret (the file reader names keys, never values).

Round 1 (config and service side, branch `t3/w31-0440`): done. Round 2 is left: the `web token`
command, packaging (postinst, postrm, packaged config), INSTALL, LIMITS and the ADR (spec §9).

## Round 2b state table (command, packaging, web; written before the code)

Source: spec §4, §5, §8, "Round 2 additions", round 2a items and the review of rounds 1 and 2a
(f1-f6). "Answers" = the UI on the listen address (`0.0.0.0` is asked on `127.0.0.1`) gives the
linkwatch sign-in style (`GET /signin.css`, 200, marker line) within 1 s.

| Case | `web token` (show) | `web token --new` | Exit |
|---|---|---|---|
| Config token set | the config token, "this token comes from the config file; `--new` does not change it" | the same line, no secret, file unchanged | 0 / 1 |
| Good file, UI answers | `Token:`, one address per up IPv4 interface (or the one `listen` address), `.local` line, `?token=` line, chat warning | new file; same text plus "every device ... must sign in again" | 0 |
| Good file, another process answers | `Token:`, "port busy, change [web] listen" in place of the addresses | new file; the same | 0 |
| Good file, nothing answers | `Token:`, "the UI does not answer ... start the service ...; if it runs: port busy, change [web] listen"; no address | new file; the same | 0 |
| `listen` on loopback | `Token:`, one line: UI is local only, how to change it | the same | 0 |
| No file, no config token (0.x) | "no web token yet: sudo linkwatch web token --new" | listen absent: prints "the UI will listen on the home network (0.0.0.0:8080)" and the restart line, asks `yes` unless `--yes` | 1 / 0 |
| Bad file (`version = 2`, format, mode) | the reason (no secret), "replace: ... --new" | "holds credentials this version cannot read", asks `yes` unless `--yes`; no `yes`: file unchanged | 1 / 0 or 1 |
| No read permission | "run with sudo (the token file is readable by root and the linkwatch group)"; no part of the file | the same when the directory is not writable; no secret | 1 |
| Group `linkwatch` missing, run as root | – | exit 1 before it writes: "create the group (install the package)"; file unchanged | 1 |
| Crash during `--new` | – | only `.web-credentials.toml.new` (0640 or narrower) can stay; the next `--new` removes it; the old file stays whole until `rename` | – |
| `--new` while the service runs | – | the service uses the new token within 2 s; open `/api/live` streams end within 2 s | 0 |
| `--qr` | after the text: a QR of `http://<first address>:<port>/?token=<secret>`; half blocks with a UTF-8 locale, else `##` / spaces | the same after the write | – |
| `--quiet` | – | prints nothing on success; errors only, never the secret | – |

| Package case (postinst `configure`, postrm) | Token file | Output |
|---|---|---|
| First install (`$2` empty), no file, no network | made by `linkwatch web token --new --yes --quiet` (one writer), 0640 `root:linkwatch` (group made first) | `web UI token: sudo linkwatch web token`; never the secret |
| First install, file exists (purge was not done, or `deploy/install.sh` before) | unchanged (same secret) | the same line |
| First install, the command fails (config token, bad config) | not made; postinst does not fail | one line naming `sudo linkwatch web token` |
| Upgrade or `dpkg-reconfigure` (`$2` set) | never made, changed or printed; listen unchanged | as before |
| Remove, then install (conffiles stay, `$2` set) | unchanged | as before |
| Purge | deleted (with its `.new` file) | – |
| `deploy/install.sh` | made if absent (same command); `deploy/linkwatch.toml` missing: copies `packaging/linkwatch.toml` | the same line |

| Web / check case | Answer |
|---|---|
| `GET /signin?next=/sessions`, then a right token | 303 to `/sessions`; the language link keeps `next` |
| `next=//evil`, `next=/\evil`, `next=http://x` | 303 to `/` |
| Locked (bad file at start) (f2) | sign-in page: "the token file on the device is not valid ... sudo linkwatch check"; never "wrong token" or "token was changed" |
| `check`, web port held by the running linkwatch | `OK web port ... (the running linkwatch service)` |
| `check`, web port held by another process | `WARN web port` + `change [web] listen` (as before) |
| `check`, token file not readable (f1) | `WARN web token` (the service may read it) + `fix: run the check with sudo ...`; never `--new` |
| File reader error text (f6) | names only known keys (`version`, `name`, `kind`, `secret`, `created`); an unknown key is "unknown key", never its text |
| Menu text (f4) | follows `control.off`: no token: "no web token: run sudo linkwatch web token --new"; bad file: "token file not valid: sudo linkwatch check"; read-only: sign in |
| File not owned by root (f7) | bad file: "owned by user id N, not root" + `chown root:linkwatch` (task 0444) |
