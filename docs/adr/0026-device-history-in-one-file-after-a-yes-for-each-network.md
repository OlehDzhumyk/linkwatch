# 0026. The device history is one file, and each network needs its own yes

* Status: proposed (task 0690; the owner has not accepted it yet)
* Date: 2026-12-22

## Context

linkwatch counts the devices of the network and stores numbers only. The owner decided on 2026-12-22 to store a history
with the IP address, the MAC address and the name of each device, at home and in other networks, with a warning.
Such a list shows who was in a place, and when. In a public network it shows other people.

Facts that limit the design:

* Session files are closed, compressed, bundled and copied. One action cannot remove a value from all of them.
* An older program refuses a config with an unknown key.
* A service has no screen, so it cannot show a warning at its start.
* A Wi-Fi name proves no network. The router MAC is the best value that needs no permission; macOS does not show it.

## Decision

The raw values are in one file of their own, `<data_dir>/device-history.json` (0600), and only after a person on the
measuring computer said yes for this one network. Specification: [home-devices.md](../design/home-devices.md).

1. **One file.** No session, event, alert, log, pack, bundle or answer for a guest has a raw value. The raw types are in
   `lw-store`, so the crates of the pack and the alerts cannot name them.
2. **A yes for each network**, bound to the router MAC. Without a yes, or in a network that is not known: counts only.
   No config key and no default gives the yes.
3. **At home** the yes includes the present sweep. **In another network** it permits only the neighbour table that the kernel
   has already. The sweep there is a separate switch, off by default.
4. **Hiding replaces** the stored values and cannot be undone. **Delete all** removes the file, each yes and the key.
5. **Automatic delete** uses two ages: the clock when it is proved, and the running time of the service always.
6. **Making more data** needs the host. Making less data needs full access. "Full access for everyone" cannot read the list.

## Consequences

* Good: one delete removes all. The session format does not change; an older linkwatch ignores the file.
* Good: no packet goes into a network of other people without an extra choice.
* Bad / cost: after a downgrade nothing deletes the file by age. The documentation must say so.
* Bad / cost: the router and the DNS servers in the network stay in the sessions, as today. The delete text says so.
* Bad / cost: networks with a virtual router address (VRRP) and all Macs have no list.
* Bad / cost: with home mode on, `lan_s > 0` sends no sweep in another network any more.
* Bad / cost: a hidden id can be tested by a person who has the file.

## Alternatives considered

* Values in the session files (`LanSample`): a delete must rewrite closed and compressed files, bundles and copies.
* A database (SQLite): a new dependency for less than 1 MB; deleted values stay in its pages without extra steps.
* The yes as a config key: it would come with a copied config, for a network that nobody looked at.
* The Wi-Fi name as identity: a public network can have the name of the home.
* Hide only on the screen: the raw values would stay in the file, and the word "hidden" would be wrong.
