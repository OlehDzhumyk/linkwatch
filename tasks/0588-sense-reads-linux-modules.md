---
id: 0588
title: Platform seam: one-shot reads of lw-sense in Linux modules, unknown elsewhere
status: todo
priority: p2
size: l
depends: 0587
branch:
---

## Why

Most reads of `/proc`, `/sys` and `/run` compile on every OS and give an empty result. Two of them then say something false: "no IPv6" and "clock not in sync". Design: sections 3.3 and 4 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [ ] Link, host, LAN, resolver, address, interface index, lease, counter, sentinel and journal path reads (each row of section 3.3 that is not a socket or a probe) are in Linux modules with a pair. The parsers stay portable.
- [ ] On another OS each read gives unknown (`None` or an error): no "no IPv6", no "not in sync", no 0.
- [ ] `lw-sense` and `lw-speed` pass `cargo check` for both targets with no warning.
- [ ] The public functions of `lw-sense` keep their signatures. If one must change to say unknown, the report names it.
- [ ] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [ ] Owned files: `crates/lw-sense/src/**`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a read that gives 0, `false` or an empty list on another OS where it means "not read"; a changed Linux parser.

Model: Opus (unknown against false). Owner-only file: no.
