---
id: 0656
title: "A timeout is evidence, not proof that the access point acted"
status: todo
priority: p3
size: m
depends: 0636, 0657
branch:
---

## Why

"The access point disconnected this device (or the association timed out)" is one fact in the code (`stages/facts.rs`, `ap_disconnect_of`).
It gives high confidence, removes the blind of a busy channel and contradicts suspects in this computer. But a full channel, a weak signal or a stopped
adapter also gives a timeout. So more evidence makes a false answer stronger. [docs/design/feature-interaction.md](../docs/design/feature-interaction.md): S4, S14, S15, X1, X5.
Do this after step 1 of task 0600 is merged (the same files) and before its step 3: "no beacon" and "no acknowledgement" must use this rule at once.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): start after step 1 of 0600 is merged (not after all of 0600). `ap_timeout_only` exists, and a timeout removes no blind on a busy channel (`blinding.rs`). The other boxes are open.

## Done when

- [ ] Two facts: the access point ended the connection (act), and nobody answered in time (symptom). Only the act gives high confidence, removes a blind and contradicts a host suspect.
- [ ] Disconnect reasons 4 and 34 are symptoms when the channel is busy (the rule of 0636) or the signal is weak; else they are an act.
- [ ] A symptom gives one line in the incident (`a_assoc_timeout`), and no first cause.
- [ ] Another path failed at the same time: carrier loss gives `a_carrier_loss_common` ("the router, its switch or its power"), not "check the cable".
- [ ] Proof beyond the router: the fixed 70 % busy channel and a weak signal are no cause (they blind nothing already, ADR 0010).
- [ ] Property test: to add a timeout, a scan after the loss, retries or a busy channel to an incident never raises the blame or the confidence of the network.
- [ ] The rows of 0636 and of 0600 step 1 with a timeout are looked at one by one; each change has a reason. `docs/INCIDENT-ATTRIBUTION.md` has the rule.
- [ ] S4, S14 and S15 give the text of the document. S14 is red on master. Each changed golden entry is explained.

## How to check

Table and property tests; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
