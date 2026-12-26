---
screen: MEASURE
covers.web: src/web/ui/src/measure.ts
enter.web: from NOW; tap switch-pt-btn => meas-dialog
---

# Start a measurement (dialog)

A person picks a point, adds a label and a note, and starts.

## States

- MEASURE-choose: point from the plan or typed, label, note. Any demo.
- MEASURE-confirm: a second step before the switch. Any demo.
- MEASURE-athome: at home the button says "Start" and there is no second step; the undo bar follows. No demo data.
- MEASURE-failed: the start failed. The demo answers the start request; a failure has no demo data.

## Scenarios

- MEASURE-S1 A person picks a point of the plan (grouped by flat) or types one, and can add a label and a note.
  by hand: web ccd1d162
- MEASURE-S2 Away from home, "Continue" asks: this closes the running session and starts a new one.
  test: web notHome
  by hand: web ccd1d162
- MEASURE-S3 At home, "Start" sends one request with no question, and the dialog closes; the bar of [shell.md](shell.md) follows.
  test: web atHome
- MEASURE-S4 When another new measurement waits to start, the dialog says so.
  test: web otherBrowsers
- MEASURE-S5 When no answer comes and nothing started, the dialog says "Not switched" and "Start" works again.
  also: web edges (undo.mjs; the name is in two files)

## Must not happen

- MEASURE-N1 A double click on the button that opens the dialog starts a measurement.
  test: web doubleClick
- MEASURE-N2 Away from home, something switches before the answer to the question.
  test: web notHome
- MEASURE-N3 A guest starts a measurement.
  also: rust a_guest_post_is_refused_before_the_handler
