---
screen: ACC-REVOKE
covers.web: src/web/ui/src/access_keys.ts
enter.web: from ACCESS; tap acc-all => acc-all-dialog
---

# Revoke all access (dialog)

The owner confirms that all devices lose their access.

## States

- ACC-REVOKE-ask: the question, with "Cancel" and "Revoke all". Seen with invented data on a scratch copy of the demo.

## Scenarios

- ACC-REVOKE-S1 "Revoke all" asks "Revoke the access of all devices?" first, and "Cancel" sends nothing.
  test: web keyList
- ACC-REVOKE-S2 One "yes" sends one request; the result says how many devices lost their access.
  test: web keyList
- ACC-REVOKE-S3 When full access for everyone stays on, the result says so and gives the command that ends it.
  test: web keyList

## Must not happen

- ACC-REVOKE-N1 "Revoke all" takes away the access of the measuring computer.
  test: web keyList
- ACC-REVOKE-N2 A double click on "Revoke all" revokes.
  test: web doubleClicks
