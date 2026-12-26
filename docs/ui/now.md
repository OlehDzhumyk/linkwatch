---
screen: NOW
covers.web: src/web/ui/src/now.ts, src/web/ui/src/first_run.ts, src/web/ui/src/topology.ts, src/web/ui/src/cards.ts, src/web/ui/src/mark.ts
enter.web: open #now => tab-now
---

# Now

A person asks three things here: is the network good, what to do, can I trust the answer.
The answer card comes first. Then the start check, "Paths", "Measuring", the mark box,
"Speed tests", "Last hour" and "Recent incidents".
Layout: [first-screen.md](../design/first-screen.md), [UI-DESIGN.md](../UI-DESIGN.md) §4.1.

## States

"Demo" names a scenario of `node scripts/ui-demo.mjs`.

- NOW-healthy: all paths answer. Demo `healthy`.
- NOW-fault: a verdict that blames a hop. Demo `wifi-weak-signal-incident`.
- NOW-onepath: one monitored path. Demo `one-path-only`.
- NOW-observer: incidents of the measuring host are excluded. Demo `host-fault-inconclusive`.
- NOW-waiting: no verdict yet. No demo data.
- NOW-nopaths: "No interfaces yet". No demo data.
- NOW-stale: no data for 60 s. Any demo: stop the harness and wait.
  The path cards keep their colours when the data is stale. Decided: they must lose them (ui-pass.md, decision 5; task 0767, not built).
- NOW-stall: the measuring host stalled. No demo data.
- NOW-canary: the canary line, healthy or not healthy. No demo data.
- NOW-alert: an outage alert was sent. No demo data.
- NOW-little: nothing or little measured. No demo data.
- NOW-startcheck: the start check card (running, result, not finished) and the first summary. No demo data.
- NOW-openrun: a bad path that still lasts is in "Recent incidents". No demo data.
- NOW-cut: the incident list is cut. No demo data.
- NOW-guest: a guest sees no addresses, and a neutral id in place of the name of the point. No demo data.
- NOW-owner: the box "Something bad now?" shows. No demo data (no `access` in `control.json`).
- NOW-readonly: "Read-only: switching needs the token." No demo data.
- NOW-offer: the question "Is this your home network?" (see [home.md](home.md)). No demo data.

## Scenarios

### Answer card

- NOW-S1 A Wi-Fi fault shows a plain sentence without interface names or numbers, then the next step. The report sentence is under "Details".
  test: web checkFirstScreenWifi
- NOW-S2 With one path and a verdict that cannot exclude the router, the next step also asks for a cable. The path strip has no cable hop.
  test: web checkFirstScreenWifi
- NOW-S3 After a sent alert, the card has one alert line; the alert text is under "Details" in the UI language. The line goes away after the recovery.
  test: web checkFirstScreenAlert
- NOW-S4 After a network outage, "All OK" comes with the last outage: layer, time and length.
  test: web checkFirstScreenOutage
- NOW-S5 With no outage, the card says "No outages in this session."
  by hand: web ccd1d162
- NOW-S6 When the measuring host stalls, the title does not blame a network layer and is not red.
  test: web checkStallView
- NOW-S7 When the measuring host stalls, the next step says not to restart the router, and only "This device" is red.
  test: web checkFirstScreenStall
- NOW-S8 A session with almost no measurement shows its own warning title and the limit, never a healthy title.
  test: web checkLittleMeasured
- NOW-S9 The canary line says that the measuring host can or cannot be trusted, in both languages.
  test: web checkNowLine
- NOW-S10 The hop that the title names stays marked. Under "Router or beyond it" the router has a warning, never the healthy colour.
  test: web checkFirstScreenNamedHop
- NOW-S11 A change of language writes the card again in that language.
  test: web fs_f07_language_switch_renders_in_place
- NOW-S28 When all paths fail and no path proves that the router answered, the title is "Router or beyond it". The next step is to look at the router; it does not say to call the provider.
  test: web checkFirstScreenRouterOrBeyond

### Stale data

- NOW-S12 After the stale limit, the card and the header pill lose their colour, the card says when the last data came, and "Switch point" is off. New data brings back the card colour and the button.
  test: web checkStale
- NOW-S13 After the stale limit, "Last hour" shows "Stale data" and the header says "No fresh data (> 60 s)".
  test: web fs_f05_live_feed_stall_reconnects_with_backoff_and_shows_stale
- NOW-S14 With stale data, the next step is "Check that linkwatch runs on the measuring host."
  by hand: web ccd1d162

### Start check

- NOW-S15 The card shows the level, the first thing to do, then the lines with a fix, failures first.
  test: web checkItemsAndLines
- NOW-S16 The owner has "Check again"; a person without control gets the command for the device.
  test: web checkControls
- NOW-S17 When the server says to wait, the button shows the seconds and then comes back.
  test: web checkRateLimit
- NOW-S18 "Hide" hides the card until the service starts again, also after a reload.
  test: web checkHide
- NOW-S19 The first summary has one line for each path; a path without data says so.
  test: web checkBaseline

### Paths, measuring, history

- NOW-S20 The Wi-Fi path card shows how busy the channel is only when the link and the scan allow it.
  test: web checkPathCard
  also: state, router and internet time and signal on a card have no test.
- NOW-S21 A guest sees no gateway address under "Details".
  test: web checkHiddenAddress
- NOW-S22 "Switch point" opens the dialog "Start a measurement".
  by hand: web ccd1d162
- NOW-S23 The owner presses "Bad now" and gets the time of the mark or the reason of the failure.
  also: `crates/lw-web/src/mark_tests.rs` `the_owner_makes_a_mark_and_a_guest_is_refused` tests the server only.
- NOW-S24 "Speed tests" lists the last tests with time, interface, speed and result.
  by hand: web ccd1d162
- NOW-S25 "Recent incidents" lists a network outage that still lasts and counts it.
  test: web checkOpenRunOrigin
- NOW-S26 The count includes incidents that are not in the cut list, and the list says so.
  test: web checkNowTotal
- NOW-S27 A press on an incident opens Sessions.
  by hand: web ccd1d162
  also: the mark of that incident on the timeline was not checked.

## Must not happen

- NOW-N1 A run that was open is shown as live when the data is stale.
  test: web checkStaleOpenRun
- NOW-N2 An outage that our own speed test or the measuring host caused counts as a network incident.
  test: web checkOpenRunOrigin
- NOW-N3 The first seconds blame a hop or show a past outage.
  test: web checkFirstScreenOutage
- NOW-N4 A link that nobody read puts a fault on the router, the provider or the internet.
  test: web checkHops
- NOW-N5 A link that nobody read is shown as not connected.
  test: web checkNotConnected
- NOW-N6 A DNS failure adds a second warning under a Wi-Fi title.
  test: web checkFirstScreenDns
- NOW-N7 A missing canary mark reads as healthy.
  test: web checkNowLine
- NOW-N8 The start check card changes the words of the answer above it.
  test: web checkHeroUnchanged
- NOW-N9 Text of a check becomes markup.
  test: web checkInjection
- NOW-N10 On a computer that cannot read a signal with a host alert, "Now" calls the check healthy (platform-signals.md §7).
  not built: web
  decision: 0405
  waits: task 0629 comes first (0631 depends on it)
