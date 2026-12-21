# 0014. A new install makes its own web token and listens on the home network by default

* Status: accepted
* Changed in part by [0021](0021-own-key-for-each-browser-full-access-only-on-the-host.md) (proposed): the token is exchanged for a key and is not kept in the cookie
* Date: 2026-12-08 (owner approved [web-token.md](../design/web-token.md) the same day)

## Context

The measuring computer often has no screen. With a manual token and a loopback listen address, a
person could not open the UI from a phone after `apt install`. A listen address on the network
without a token would show addresses, Wi-Fi names and neighbour networks to everyone there.

Facts that limit the design:

1. `dpkg` replaces a conffile that the person did not change. An upgrade can therefore remove
   the old `listen` line.
2. apt and unattended upgrades write the postinst output to logs.
3. A restart of the service makes a gap in the measurement, and the service runs no subprocesses.
4. Phones do not trust a certificate that a home device makes for itself.

## Decision

The first install of the package makes a random token in its own file, and the UI listens on the
home network only when the token comes from that file.

* The file is `/etc/linkwatch/web-credentials.toml`, mode 0640, `root:linkwatch`. It is not a
  conffile. `purge` deletes it. The postinst never prints the token.
* The token has 130 random bits (26 characters of lowercase base32).
* `[web] token` in the config wins over the file.
* `[web] listen` is optional. Absent, with the token from the file: `0.0.0.0:8080` (IPv4 only).
  In all other cases: `127.0.0.1:8080`.
* An upgrade never makes or changes the file, so it never opens the UI to the network.
* `sudo linkwatch web token` shows the token and the addresses; `--new` replaces the token. The
  running service reads the file again within 2 s.
* A bad token file does not stop the measurement and never opens the UI.

## Consequences

* Good: after the install, one command gives all that a person needs to open the UI on a phone.
* Good: an existing installation keeps its listen address after an upgrade.
* Bad / cost: the UI is plain HTTP. A device that can see the network traffic can capture the
  token ([INSTALL](../INSTALL.md#web-ui-security-plain-http), [LIMITS](../LIMITS.md)).
* Bad / cost: the sign-in page is reachable on every IPv4 address of the computer, also on a
  guest Wi-Fi or a VPN.
* Bad / cost: a person on 0.x must run `--new` and restart to get the automatic way.

## Alternatives considered

* Keep loopback and a manual token: a person without a screen cannot open the UI.
* Print the token in the postinst: the token stays in apt logs.
* Put the token in the config file: `dpkg` conffile handling then owns a secret, and a new token
  needs an edit and a restart.
* Make the token file on upgrade too, and keep loopback: a file that nothing uses (owner, no).
* Listen on `[::]`: a global IPv6 address can be reachable from the internet.
* HTTPS: needs a certificate that phones trust and a domain name. Not in 1.0.
