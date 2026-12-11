---
id: 0313
title: "1.0 R4: one list of what linkwatch cannot see, in the docs and in the report where it applies"
status: done
priority: p1
size: s
depends:
branch: t3/w19-0313
---

## Why

docs/RELEASE-1.0.md R4. Owner decision O2 changed to b (2026-12-06): IPv6 probing is planned for
1.0 (task 0228); until it lands, IPv6 is not probed yet. Owner decision O3: a continuous mode is
planned (task 0326); until then sessions above about 30 days are not supported. "Name what is
unknown" is an owner rule.

## Done when

- [x] One list in `docs/LIMITS.md`: IPv6, the radio or router on one path (ADR 0010), a DNS server that
      fails only part of the time while another answers (the report names a server that answered no
      query, task 0370), paths on different networks, sessions
      above about 30 days.
- [x] The report (Markdown and support pack, EN and UK) shows the item that applies to the session:
      one path, a session above 30 days, an IPv6 address on a path.
- [x] A test per shown item fails when the line is missing.

## How to check

`TARGET_VOLUME=lw-target-0313 sh scripts/verify-changed.sh`.

## Result

The report shows two items: one path, and a session longer than 30 days (exactly 30 days shows no
line). The IPv6 report line is not done: the session data holds no IPv6 address field. Add it with
task 0228. Paths on different networks are in docs/LIMITS.md only: one session holds no fact that
proves it.
