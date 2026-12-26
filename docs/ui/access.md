---
screen: ACCESS
covers.web: src/web/ui/src/access.ts, src/web/ui/src/access_text.ts, src/web/ui/src/access_keys.ts
enter.web: open #access => tab-access
---

# Access

The owner lets a waiting browser in with its code, and ends the access of devices.
Design: [web-pairing.md](../design/web-pairing.md), [access-model.md](../design/access-model.md), [home-mode.md](../design/home-mode.md).

## States

The demo does not serve the pairing routes. ACCESS-requests and ACCESS-devices were seen with invented data on a scratch copy of the demo; the other states were not seen.

- ACCESS-requests: waiting browsers and the code field, view or full access.
- ACCESS-devices: devices with access; "Revoke all"; end old sign-ins.
- ACCESS-everyone: a note when everyone on this network has full access.
- ACCESS-onlyhost: an action is possible only on the computer itself.
- ACCESS-notowner: `#access` shows Now; the menu has no "Access".

## Scenarios

### A new device

- ACCESS-S1 Each waiting device shows its browser, address, network and time of wait, and has only "Reject".
  test: web twoDevices
- ACCESS-S2 "Let in" is on only after the typed code matches one device, and the page names that device.
  test: web twoDevices
- ACCESS-S3 A device that stops waiting takes the match with it, and the page says so.
  test: web deviceLeaves
- ACCESS-S4 Only the measuring computer gets the choice "Full access"; "View only" is the default and comes back after each device.
  test: web rights
- ACCESS-S5 A refused action says why and what to do, and never says who has access.
  test: web refusals

### Devices with access

- ACCESS-S6 A row names, before "Revoke", the other devices that lose access with it.
  test: web keyList
- ACCESS-S7 When a person ends the access of their own browser, the page says that the sign-in is over.
  test: web keyList
- ACCESS-S8 When everyone on the network has full access, the page says that a revoked device still gets in.
  test: web withoutKey

## Must not happen

- ACCESS-N1 A guest or a browser with no key gets the lists, or stays on "#access".
  test: web visibility
  also: rust a_guest_reads_but_not_the_owner_only_routes
- ACCESS-N2 A pairing code from an answer shows on the page.
  test: web values
  also: rust only_the_command_on_the_host_gets_a_code
- ACCESS-N3 A late or old answer lets in a device other than the one that the page names.
  test: web codeField
- ACCESS-N4 A revoked access, or a guest access from before a new owner token, gets in again.
  also: rust a_revoked_guest_is_signed_out_and_its_live_stream_ends, a_new_owner_token_ends_every_guest_also_across_a_stop
