---
id: 0717
title: "Console 1: the code, the key, the signature and the permit (library)"
status: todo
priority: p3
size: m
depends: 0577
branch:
---

## Why

A console must prove itself to a meter, and a listener on the Wi-Fi must not get its rights. All later steps use this one library.
Accepted by the owner, 2026-12-23. No work before the pause ends.
Specification: sections 4.1, 4.3 and 5 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] A new crate `lw-meters` in the layer "extensions": the code of 4 digits, the SPAKE2 exchange for two codes, the key K, the signature of a request and of an answer, the permit, the proof of K and of S. No file, no socket, no clock, no tokio.
- [ ] The key exchange is a library (`spake2`, or the second choice of section 4.1), never own curve code. The report names version, audit state and each new crate in `Cargo.lock`. `cargo deny check` is green.
- [ ] Right code: both sides have the same K. Wrong code, a changed message, another id or another right: the proof fails. One table row for each.
- [ ] Test: a recorder has all messages of a good pairing and tries all 10 000 codes with the public functions. None gives K. Red when K comes from the code by HMAC.
- [ ] The rules of section 4.1 as pure functions with the time as an input: change after 60 s, old code good for 30 s, 5 tries, a broken exchange is a try, one exchange at a time. One table row for each edge (59 s, 60 s, 89 s, 91 s; try 5 and 6).
- [ ] Codes are even over `0000` to `9999` and keep their first zeros. Test: random bytes that would give a preference are thrown away.
- [ ] Fixed test values: a table of inputs and results for K, a request, an answer, the sealed secret and both proofs. A second, simple calculation in the test makes them, not the code under test. The primitive has a published HMAC-SHA-256 vector.
- [ ] One changed byte in each of method, path, body, `seq`, `epoch`, `nonce` or status makes the signature wrong. One table row for each field.
- [ ] Two requests that give the same text when their fields are joined (`path` "/a" + body "b", `path` "/ab" + empty body) have different signatures. Red without the length before each field.
- [ ] An answer with a good signature for request 1 is refused for request 2. A request that is sent back as an answer is refused.
- [ ] The same `seq`, a lower `seq` and an old `epoch` are refused, and the refusal is signed for the `nonce` of the request. A request with a wrong signature changes no state: the next good one passes.
- [ ] The two permits of one test hide the same S, and the two hidden values differ. `Debug` of each secret type prints no secret (test).
- [ ] The comparison of signatures takes constant time (`verify_slice` or the like). `hmac` is a direct dependency; the gate `core-tree` is green.
- [ ] A security review of the pairing and the signature by a reviewer that did not write the code. Its result is in the report. 0718 waits for it.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. No network.

Files you own: `crates/lw-meters/**`, `Cargo.toml`, `Cargo.lock`, `tests/layers.rs`, `docs/ARCHITECTURE.md` (§3.0), `tasks/0717-*.md`
