# 0021. Each browser has its own key; only the host gives full access

* Status: accepted (owner, 2026-12-21: decisions 2A and 3A of task 0564, the spec, and full access for everyone at home)
* Date: 2026-12-21

## Context

Task 0564, spec [home-mode.md](../design/home-mode.md). At home a sign-in must not end after 90 days.
Today every full-access browser holds the shared owner token (ADR 0016), so one lost phone cannot be
revoked alone, and any owner browser can make another owner. The host has no sign-in of its own.
A loopback address proves nothing: other local users and a proxy on the host have it too.

ADR 0017 says that no content of the service-written file can make an owner. Own keys for full access
need exactly that. The service user can already read the owner token (0640 `root:linkwatch`), so
who can write the key file as that user already has full access.

## Decision

Each browser gets its own key, and only a request from the host with a host credential gives full access.

* The service-written file `web-guests.toml` gets `version = 2` with the kinds `host`, `full` and `view`.
  It stores SHA-256 hashes only. Any content that the reader does not know makes the whole file bad.
* No cookie holds the owner token any more. The token in the form, in the URL or in the QR is exchanged
  for a `full` key. Old cookies with the token are exchanged for at most 90 days (from a synced clock).
* `sudo linkwatch web open` prints a one-time link (60 s, one use, memory only). It gives a `host` key,
  which counts only from the host itself.
* Full access is given only by a `host` key or by the owner token as Bearer, both from the host itself.
  A `full` key approves view access only, and view keys that it approved end with it.
* Home mode alone gives no right to anybody without a key.
* A separate choice, off by default, gives everyone on the confirmed home network full access without a key.
  Only the host turns it on; each device with full access turns it off. It gives no host action and no right over
  keys. Each unknown fact (router, Wi-Fi security, network path, `Host`) means no access.

## What this changes

| ADR | Was | Now |
|---|---|---|
| 0014 | the token is pasted once and stays in the cookie for 90 days | the token is only exchanged for a key; at home the key is renewed |
| 0016 | a full approval gives the owner token | it gives an own key |
| 0016 | any owner browser approves full access | only the host; other full browsers approve view access |
| 0016 | one full approval cannot be revoked alone | it can |
| 0016 | `GET /api/pair` gives codes to an owner browser | codes go only to the command on the host |
| 0017 | the file holds only `kind = "view"`; no content can make an owner | version 2 holds `host` and `full` too |
| 0017 | at most 20 entries, no end date | 36 and 4 host keys, each with an end date |

The rest stays: listen address, token file, `web token --new` ends every key, code life and limits, wait
secret, role table, masking for guests, hashes only.

## Consequences

* Good: the owner of a private network can end all codes there with one choice.
* Bad / cost: with that choice, SSID, router MAC and the Wi-Fi password decide on access. Each device there controls
  the measurement, a revoked one too, and so do the clients of a proxy on another LAN device that hides them.
* Good: a lost phone is revoked alone, and it cannot leave a second full key behind.
* Good: a copied host key is useless on another device, except through a proxy on the host; the owner token is not in daily traffic.
* Bad / cost: a program on the host that copies a host key can approve a `full` key with it. That key stays when the host key is
  revoked after the claim; a revoke before the claim ends the approval.
* Bad / cost: a write access to the key file as the service user now gives full access by itself.
* Bad / cost: the commands send the owner token to the port, but only on a connection that the owner of the data
  directory accepted, or root when root also listens on the port (task 0575). Where the kernel tables (`/proc/net/tcp`, `tcp6`) cannot be read they
  send nothing, and a local user who holds the port can block them.
* Bad / cost: plain HTTP stays. A copied `full` key of a device that is used at home has no end date.
* Bad / cost: a phone can no longer give another device full access, in any mode.
* Bad / cost: after a downgrade the file is bad: devices sign in again with the token.

## Alternatives considered

* Trust every request from loopback: every local user, program and proxy client becomes owner (owner, no).
* Home alone gives everyone full access: the owner wants it only as a choice that names its effect.
* A device in the mode "everyone" can approve or revoke: its keys would stay after the mode ends.
* Keep the shared token and drop the 90 days: one lost phone needs a new token for all (owner, no).
* Keys in the root-owned token file: the service would write the file with the owner secret, or root would
  act for each device (as in ADR 0017).
* A second file for full keys: two readers, two lists, and a revoke that must reach both.
