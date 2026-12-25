# Scenario playbooks

Each playbook starts from a symptom that a person sees. It gives the steps level by level: start
at `basic`, do the free physical step, then raise the evidence level. It also says when to send
the support pack, and to whom.

Source: [design/EVIDENCE-AND-CANARY.md](design/EVIDENCE-AND-CANARY.md) §7.4. Levels:
[design/evidence-levels.md](design/evidence-levels.md). Advisor codes: [ADVISOR.md](ADVISOR.md).
Rows: [FAILURE-SCENARIOS.md](FAILURE-SCENARIOS.md).

## How to use

1. Find the symptom below. In the web UI, open Diagnostics, then "I have this problem".
2. Do the first step that is not done. The web UI shows it with the current state: the level in
   force, the cable path, and the start check.
3. If the problem stays, do the next step. The escalation advisor (ADVISOR.md, "After incidents")
   says the same steps after blinded incidents.
4. Send the pack only when the playbook says so.

Rules:

- A playbook names no cause and changes no verdict. The analyzer decides the verdict.
- The free physical step comes before `diagnose` and `deep`.
- `deep` is time-limited: `sudo linkwatch level deep --hours 48`, or the web UI (owner token).
- `diagnose` needs root once: `sudo linkwatch level diagnose`, then restart the service.

One typed table holds the rows, the codes, the physical steps and the level of each playbook:
`src/web/ui/src/playbooks.ts`. The UI shows it. The UI check
(`src/web/ui/test/playbooks.mjs`, run by `npm run check`) fails when this file and the table
differ, or when a row or an advisor code does not exist.

Honest limit: the claim "about 90 % of home scenarios" is not measured. Only the fault lab
([FAULT-LAB.md](FAULT-LAB.md), not built yet) can score it against known faults.

## P1. Wi-Fi drops in the evening

- Rows: A1, A2, A12, A13, B2
- Codes: `no_wired_path`, `wifi_power_save`, `escalate_diagnose`
- Start: `basic` for one night.
- Physical step: add a cable path (Ethernet to the router). Turn off Wi-Fi power save.
- Raise to: `diagnose`. The journal gives the supplicant reasons of each disconnect.
- Send the pack: when the verdict is Wi-Fi and the observer is clean. Send it to the landlord or
  the router admin. Never to the ISP.

## P2. Whole internet down at night

- Rows: A3, A4, A5, B6, B7
- Codes: `no_wired_path`, `escalate_deep`
- Start: `basic`.
- Physical step: add a cable path to the router.
- Raise to: `deep` for 48 h. It traces the route on each incident.
- Send the pack: when both paths give a line or upstream verdict. Send it to the ISP.

## P3. Slow in the evening

- Rows: A8, A9, B8
- Codes: `escalate_deep`
- Start: `basic` with speed tests.
- Physical step: stop large downloads on the measuring host.
- Raise to: `deep`. It traces the route on each incident.
- Send the pack: when the evening congestion is beyond the router. Send it to the ISP.

## P4. Only one device has problems

- Rows: A17, A18, B1
- Codes: `escalate_diagnose`
- Start: `basic` in the room of that device.
- Physical step: measure next to that device. Compare the points.
- Raise to: `diagnose`. The journal gives the driver facts.
- Send the pack: not until a second point agrees.

## P5. Problems after a router reboot

- Rows: A3, A11, A14
- Codes: `escalate_diagnose`
- Start: `basic`.
- Physical step: none.
- Raise to: `diagnose`. The journal gives the DHCP facts; `basic` already reads the leases.
- Send the pack: when the verdict is a router fault. Send it to the router admin.

## P6. Video calls stutter

- Rows: A1, A9, A10, B9
- Codes: `no_wired_path`, `escalate_deep`
- Start: `basic` with the profile `detailed`.
- Physical step: add a cable path.
- Raise to: `deep` for 48 h.
- Send the pack: by the verdict, as in P1 (Wi-Fi) or P3 (congestion).

## P7. Names do not resolve

- Rows: A6, C7
- Codes: none
- Start: `basic`. It reads the DNS server classes (task 0224).
- Physical step: none.
- Raise to: none.
- Send the pack: when the provider DNS class fails, to the ISP. When the router class fails, to
  the router admin.

## P8. Dispute with the ISP or the landlord

- Rows: A2, A3, A4, A5
- Codes: `no_wired_path`, `escalate_deep`
- Start: `basic` for 7 days.
- Physical step: add a cable path. Keep the observer clean (no other load on the host).
- Raise to: `deep` for 48 h before the call.
- Send the pack: when the readiness of the pack is not `Low`.

## P9. The measuring host itself is unstable

- Rows: B1, B2, B3, B4, B5, B6, B11
- Codes: `escalate_diagnose`
- Start: `sudo -u linkwatch linkwatch check --deep`.
- Physical step: use mains power. Try another adapter.
- Raise to: `diagnose`. The journal gives the kernel facts.
- Send the pack: never. Repair the host first.

## P10. Roaming between access points

- Rows: A10, A13
- Codes: `escalate_diagnose`
- Start: `basic`.
- Physical step: none.
- Raise to: `diagnose`.
- Send the pack: when the verdict is Wi-Fi. Send it to the router admin.
