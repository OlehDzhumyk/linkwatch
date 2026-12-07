---
id: 0313
title: "1.0 R4: one list of what linkwatch cannot see, in the docs and in the report where it applies"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

docs/RELEASE-1.0.md R4 and owner decisions O2, O3 (defaults accepted 2026-12-06): IPv6 is not
probed in 1.0; sessions above about 30 days are not supported. "Name what is unknown" is an
owner rule.

## Done when

- [ ] One list in `docs/LIMITS.md`: IPv6, the radio or router on one path (ADR 0010), a DNS server that
      fails only part of the time while another answers (the report names a server that answered no
      query, task 0370), paths on different networks, sessions
      above about 30 days.
- [ ] The report (Markdown and support pack, EN and UK) shows the item that applies to the session:
      one path, a session above 30 days, an IPv6 address on a path.
- [ ] A test per shown item fails when the line is missing.

## How to check

`TARGET_VOLUME=lw-target-0313 sh scripts/verify-changed.sh`.
