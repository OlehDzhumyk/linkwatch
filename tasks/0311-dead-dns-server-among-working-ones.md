---
id: 0311
title: "1.0 A10: a dead DNS server among working ones is reported, or listed as unknown"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

docs/RELEASE-1.0.md A10 (review 0303 follow-up). All paths ask the same DNS server in the same
second now. When one of two configured servers is dead and the other answers, the verdict is
`AllOk` and nothing says that one server is dead. A person who uses the dead one on another device
gets no hint.

## Done when

- [ ] A test with two servers, one dead for the whole session: the report names the dead server
      (a finding or a note), or the "cannot see" list (task 0313) names this case. Pick one and
      write why in the Result.
- [ ] The verdict stays `AllOk` (no network blame for a server the paths did not need).

## How to check

`TARGET_VOLUME=lw-target-0311 sh scripts/verify-changed.sh`.
