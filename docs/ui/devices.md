---
screen: DEVICES
not built: web
decision: ADR-0026
waits: the web UI comes after the command (home-devices.md §11); the API is task 0696
---

# Devices (planned)

The history of the devices of a network. A person says yes for each network.
Design: [home-devices.md](../design/home-devices.md), [ADR 0026](../adr/0026-device-history-in-one-file-after-a-yes-for-each-network.md).
The texts are in the design (§5, §6.3, §8.2); they are not in the locale files yet.
The layout is not designed. The question after home mode is on [HOME](home.md).

## States

The API gives these states (§8.2).

- DEVICES-noanswer: no yes and no "no" for this network; the page shows the option.
- DEVICES-list: recording; the list of this network.
- DEVICES-off: recording is off; the list stays.
- DEVICES-paused: the yes is for home, and this is not the home network now.
- DEVICES-unknown: the network cannot be told, or the system does not give the router address (Mac); no yes is possible.
- DEVICES-file: the file is bad or from a newer version; nothing is recorded or overwritten.
- DEVICES-ask: the question in another network, with the stronger warning.

## Scenarios

- DEVICES-S1 The list shows each device: label first, name from the network, addresses, MAC, and seen now or not seen since a time, with marks for a private address and for answers for other addresses (home-devices.md §8.2, §9).
  open: Where is the list: its own view, or a part of a present one? The design says the layout comes in the UI pass.
- DEVICES-S2 Above a list from the passive read, a note says that only devices that talked to this computer are there (§4.1, §8.2).
- DEVICES-S3 In another network, when a list is on somewhere, the page asks one time: the search for devices is not selected, hiding and 7 days are selected, "No" has the focus and is remembered (§3.3, §5.2).
  open: On which view does the question show?
- DEVICES-S4 A person gives a device a label of at most 40 characters (§8.2).
- DEVICES-S5 "Delete one" says that the device comes back, and offers not to store it again (§6, §8.2).
- DEVICES-S6 "Hide" says that the old values are deleted and cannot come back; then a device shows as a number (§6, §6.1).
- DEVICES-S7 Before "delete one network" or "delete all", the page says what stays outside the file (§6.3).
- DEVICES-S8 A person turns recording off, the search off, or sets how long a device stays; off deletes nothing (§6).
- DEVICES-S9 Only the measuring computer gets the controls that store more: yes, search on, stop hiding, longer period (§8).
- DEVICES-S10 When a limit removed entries, the list says how many went (§7).
  open: The stored field for this count is only a proposal (§7.3; HANDOFF §4 row 9).

## Must not happen

- DEVICES-N1 A guest, a view-only browser or "full access for everyone" reads the list (§8).
- DEVICES-N2 A value of a device goes into browser storage, or stays on an open page more than 60 s after the server stops giving it (§6.3).
- DEVICES-N3 A name from the network or a label becomes HTML in the page (§8.2, §9).
- DEVICES-N4 A failed delete reads as done (§6).
