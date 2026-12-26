---
screen: DIAG
covers.web: src/web/ui/src/audit.ts, src/web/ui/src/problem.ts, src/web/ui/src/playbooks.ts, src/web/ui/src/wifi.ts, src/web/ui/src/spectrum.ts, src/web/ui/src/system.ts, src/web/ui/src/events.ts
enter.web: open #diag => tab-diag
---

# Diagnostics

A person reads the advice, follows a problem playbook, looks at the Wi-Fi links and the
networks around, checks the measuring host and the router. Chips at the top move to a
section. Layout: [UI-DESIGN.md](../UI-DESIGN.md) §4.4.

## States

Demo: any scenario. The scan needs the demo data fix of [README.md](README.md).

- DIAG-advice: "Recommendations", with a count.
- DIAG-problem: a playbook for a chosen problem, with the evidence level.
- DIAG-wifi: link cards and the networks around, with filters; "No scan results yet." before the first scan.
- DIAG-host: measuring host and session, router, LAN sweep, evidence level. The demo does not serve the level.
- DIAG-events: events of the measuring host and security.
- DIAG-audit: the folded router audit and CVE check.

## Scenarios

### Sections and advice

- DIAG-S1 A chip at the top moves to its section; the "Audit" chip also opens the folded audit.
  by hand: web ccd1d162
- DIAG-S2 An advice action names the limit with its real value.
  test: web checkPrintedDbm

### I have this problem

- DIAG-S3 A person picks a problem and sees one next step for the present state.
  also: web checkProblemView (`ak ui` does not find this name)
- DIAG-S4 A start check that says NO-GO is fixed first; with no cable path, the free physical step comes before a higher level.
  also: web checkStepPicker (`ak ui` does not find this name)

### Wi-Fi

- DIAG-S5 The link card shows the load that the access point announces, and says when the adapter gives no noise floor.
  test: web checkWifiLink
- DIAG-S6 A survey of another channel than the channel of the link is not shown.
  test: web checkWifiLink
- DIAG-S7 The list of networks filters: "All", "Our network", "Interfering", 2.4 GHz and 5 GHz.
  by hand: web ccd1d162
- DIAG-S8 A network with no name shows the end of its BSSID.
  test: web checkSpectrumLabels

### Router, measuring host and events

- DIAG-S9 The boxes show the measuring host, the router and the LAN sweep of the present session.
  by hand: web ccd1d162
- DIAG-S10 Only the owner gets the control for the level "deep"; another person reads "Only the owner can set deep."

### Router audit

- DIAG-S11 Without a web token, the audit says why, and the probe and the CVE check are off.
- DIAG-S12 The CVE check names a firmware or model from the audit only when a login gave it or the owner typed it (CVE-ANALYZER §4.1, task 0617).
  not built: web
  decision: 0282
- DIAG-S13 Before the click, the card shows the exact requests and says that NVD and CISA see the public address (CVE-ANALYZER §7.1).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)
- DIAG-S14 The owner picks a supported product when the audit cannot tell it (and the channel of a typed RouterOS version), and gets one verdict with its tone and next step (CVE-ANALYZER §4.2, §4.5, §4.6).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)
- DIAG-S15 Under the verdict: counters, the list by applicability with the reason, the sources with dates, and the limits of the check (CVE-ANALYZER §8).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)
- DIAG-S16 A saved result shows without a new request; for another router or a changed firmware the card says so and shows no verdict (CVE-ANALYZER §7.2).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)

## Must not happen

- DIAG-N1 A guest sees a gateway address of the router.
  test: web checkHiddenAddress
  also: rust a_guest_gets_no_gateway_from_the_advice, a_guest_gets_no_gateway_from_the_router_audit
- DIAG-N2 A guest starts a router probe or a CVE check.
  also: rust a_guest_post_is_refused_before_the_handler
- DIAG-N3 A value that the adapter did not give shows as 0.
  test: web checkWifiLink
- DIAG-N4 The page keeps the router password or the SNMP community after it sends the probe.
- DIAG-N5 The card is green when the data is old or incomplete, or one CVE is unknown (CVE-ANALYZER §4.5).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)
- DIAG-N6 A guest, or anybody on a server without a token, reads the CVE result (CVE-ANALYZER §8).
  not built: web
  decision: 0282
  waits: tasks 0617 and 0705 come first (task 0620 depends on them)
