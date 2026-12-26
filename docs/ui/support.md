---
screen: SUPPORT
covers.web: src/web/ui/src/support.ts, src/web/ui/src/escalate.ts
enter.web: from SESSIONS; tap support-open-btn => support-dialog
---

# Support and escalation report (dialog)

A person picks who reads the report, its language and what to hide, then copies or
downloads it.

## States

- SUPPORT-ready: audience, language, redaction, text, download, print, copy. Seen on a scratch copy of the demo (see [README.md](README.md)).
- SUPPORT-notready: the session is not ready for the chosen audience. No demo data.

## Scenarios

- SUPPORT-S1 The dialog shows the audience, the language, the redaction, a ticket text with its length, and says what each redaction hides.
  by hand: web ccd1d162
- SUPPORT-S2 When the fault is only on the Wi-Fi, only under own load or from a second DHCP server, or the measuring computer was not clean, the dialog warns first, selects no recipient and shows no ticket text. A router fault does not do this.
  test: web checkSupportDialog
- SUPPORT-S3 Without a recipient, "Copy text" and both downloads are off.
- SUPPORT-S4 When another reader fits better, the dialog offers to switch to them.
- SUPPORT-S5 Where the browser cannot copy, "Copy text" selects the text and says which keys copy it.
- SUPPORT-S6 A report that cannot be built says so and asks to check the selected sessions.
- SUPPORT-S8 Until the person chooses a redaction, the request holds none and the list shows the level of the report: strict for the provider and the landlord, standard for the router admin.
  test: web checkSupportLevel
  also: rust a_support_report_without_redact_is_strict_for_the_provider_and_the_landlord
- SUPPORT-S9 A chosen redaction stays when the person changes the audience or the language, also in the downloads.
  test: web checkSupportLevel
- SUPPORT-S7 The ticket says which signals are missing, and does not list the measuring computer as excluded (platform-signals.md §7).
  not built: web
  decision: 0405
  waits: task 0629 comes first (0631 depends on it)

## Must not happen

- SUPPORT-N1 A Wi-Fi-only fault or a distrusted measurement goes to the provider by default.
  test: web checkSupportDialog
- SUPPORT-N2 A guest's report holds a session note, a Wi-Fi name, a gateway address or the name of a place.
  also: rust a_guest_gets_no_home_value_from_the_support_report, no_guest_route_gives_an_address_a_mac_an_ssid_a_mac_form_name_or_the_name_of_a_place
- SUPPORT-N5 A redaction chosen for one report counts for the next one.
  test: web checkSupportLevel
- SUPPORT-N6 The text of "standard" calls it safe, or does not say that addresses and names are visible.
- SUPPORT-N3 The dialog lets a browser without control choose a report with no redaction.
- SUPPORT-N4 A late answer for an old choice replaces the text of the present choice.

