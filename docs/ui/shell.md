---
screen: SHELL
covers.web: src/web/ui/index.html, src/web/ui/src/main.ts, src/web/ui/src/cards.ts, src/web/ui/src/home.ts, src/web/ui/src/live.ts, src/web/ui/src/keyless.ts, src/web/ui/src/undo.ts, src/web/ui/src/system.ts, src/web/ui/src/ui.ts
enter.web: open #now => conn
---

# Frame

A person sees the connection, the current measurement point and the verdict, changes the
view, and sets language and theme in the menu.

## States

- SHELL-live: "Live". Any demo.
- SHELL-connecting: "Connecting" and "Reconnecting". Any demo: stop the harness.
- SHELL-stale: "No fresh data (> 60 s)". Any demo: stop the harness and wait.
- SHELL-menu: language, theme, "Access" (owner only) and the version line. Any demo; "Access" has no demo data.
- SHELL-badge: the home mode badge. No demo data.
- SHELL-alerts: a bar above the views for lost records, a router error or a critical advice, and a dot on "Diagnostics". Demo `host-fault-inconclusive`.
- SHELL-keyless: a browser without a key waits 30 s before the sign-in page; "Sign in now". No demo data.
- SHELL-undo: the bar after a measurement start at home, with "Cancel". No demo data.

## Scenarios

### Views and connection

- SHELL-S1 The address keeps the view and the session: a reload opens the same place. `#live`, `#wifi` and `#system` open their new views; an unknown address opens "Now".
  by hand: web ccd1d162
- SHELL-S2 The header dot shows the connection; a screen reader gets "Live" or "Reconnecting". A lost feed is tried again after 1, 2, 4, 8, 16 and then 30 s.
  test: web fs_f05_live_feed_stall_reconnects_with_backoff_and_shows_stale
- SHELL-S3 After 60 s with no data, the header says "No fresh data (> 60 s)" and the verdict pill loses its colour.
  test: web fs_f05_live_feed_stall_reconnects_with_backoff_and_shows_stale
  also: web checkStale (the pill)
- SHELL-S4 A change of language writes the frame and the open view again. The chosen session, the event filter and an open section stay.
  test: web fs_f07_language_switch_renders_in_place

### Alert bar and menu

- SHELL-S5 A problem of the measuring host (power, clock, Wi-Fi power save, heat, load) shows in a bar above the view, with "Open diagnostics", and "Diagnostics" gets a dot.
  by hand: web ccd1d162
- SHELL-S6 The chosen theme stays after a reload.
  by hand: web ccd1d162
- SHELL-S7 When this browser cannot start measurements, the menu says why, in the UI language.
  test: web checkMenuText

### Access ends

- SHELL-S8 When the sign-in ends on an open page, the browser goes to the sign-in page and returns to the same place later.
  test: web checkOpenTab
  also: web checkStatuses (403 and 503 keep the page)
- SHELL-S9 A browser with no key that loses access shows a line and "Sign in now", and tries for 30 s before the sign-in page.
  test: web stops

### A new measurement at home

- SHELL-S10 After a start at home, a bar counts 5 s, and "Cancel" stops the start.
  test: web cancels
  also: web atHome (the bar and the count)
- SHELL-S11 A second owner page shows the waiting start and can cancel it.
  test: web otherBrowsers
- SHELL-S12 A start that did not happen says why and stays until "Close", also on a page that opens later.
  test: web notStarted

## Must not happen

- SHELL-N1 A token in the address is copied into the address of the sign-in page.
  test: web checkOpenTab
- SHELL-N2 Lost access makes a loop of requests or of sign-in pages.
  test: web stops
- SHELL-N3 The second press of a double press on "Start" cancels the start.
  test: web cancels
- SHELL-N4 A page that did not see the wait says that the measurement started.
  test: web notStarted
