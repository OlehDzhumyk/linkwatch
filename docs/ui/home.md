---
screen: HOME
covers.web: src/web/ui/src/home.ts, src/web/ui/src/home_card.ts, src/web/ui/src/home_ask.ts, src/web/ui/src/home_text.ts
enter.web: from NOW; tap home-badge => home-dialog
---

# Home mode (dialog)

A person makes this network the home network or turns that off.
Design: [access-model.md](../design/access-model.md).

## States

The demo does not serve `/api/home`. HOME-off and HOME-question were seen with invented data on a scratch copy of the demo; the other states were not seen.

- HOME-off: home mode is off.
- HOME-home: this is the home network.
- HOME-away: this is another network.
- HOME-changed: the router changed.
- HOME-unknown: the network is not known.
- HOME-question: a question before the home network is saved, the router is new, or everyone gets access.

## Scenarios

- HOME-S1 The badge says "Home", "Home · open to all", "Not home" or "Router changed", as this computer is now; a device without the right to change sees no button.
  test: web cells
- HOME-S2 With an offer, "Now" asks "Is this your home network?". "No" hides the question, also after a reload, and the card keeps "Turn on".
  test: web setUp
- HOME-S3 Before the network is saved, a question shows it; nothing is sent before the answer, and "Cancel" sends nothing.
  test: web setUp
- HOME-S4 When home mode cannot be turned on, the card says why, and has no button.
  test: web noHome
- HOME-S5 "Full access for everyone" says who gets in before it starts; turning it off is one press.
  test: web everyone
- HOME-S6 With "everyone" on, a new router or a new Wi-Fi name says before "Yes" that the choice ends.
  test: web everyone
- HOME-S7 When an answer to a change is lost, the page says that the change can have worked, and reads the state again.
  test: web answers
- HOME-S8 When only the home state stops answering, the badge loses its colour after 16 s and the card says that the state can be old.
  test: web oldState
- HOME-S9 After home mode is turned on, or a new router is confirmed, a second question offers to keep a list of devices; "No" has the focus (home-devices.md §3.3, §5.1).
  not built: web
  decision: ADR-0026
  waits: the web UI comes after the command (home-devices.md §11); the API is task 0696

## Must not happen

- HOME-N1 A device other than the measuring computer gives more access, also with a hidden button.
  test: web cells
- HOME-N2 A double click confirms a question.
  test: web doubleClicks
- HOME-N3 A network that changes under an open question is saved.
  test: web changes
- HOME-N4 A Wi-Fi name becomes part of the page, or goes into an address or browser storage.
  also: web edges (home.mjs; the name is in two files)
- HOME-N5 A yes to the device list comes from another device than the measuring computer, or for a network that changed under the question (home-devices.md §3.3).
  not built: web
  decision: ADR-0026
  waits: the web UI comes after the command (home-devices.md §11); the API is task 0696
