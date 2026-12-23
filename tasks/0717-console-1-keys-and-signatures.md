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
No work before the owner accepts the draft and ends the pause.
Specification: sections 4.1, 4.3 and 5 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] A new crate `lw-meters` in the layer "extensions": the code of 16 characters, the key K, the signature of a request and of an answer, the permit, the proof of K and of S. No file, no socket, no clock, no tokio.
- [ ] The alphabet and the parser of the pairing code move out of `lw-web`; one copy exists. The code of a browser keeps its 8 characters, and its tests do not change.
- [ ] Fixed test values: a table of inputs and results for K, a request, an answer, the sealed secret and both proofs. A second, simple calculation in the test makes them, not the code under test. The primitive has a published HMAC-SHA-256 vector.
- [ ] One changed byte in each of method, path, body, `seq`, `epoch`, `nonce` or status makes the signature wrong. One table row for each field.
- [ ] Two requests that give the same text when their fields are joined (`path` "/a" + body "b", `path` "/ab" + empty body) have different signatures. Red without the length before each field.
- [ ] An answer with a good signature for request 1 is refused for request 2. A request that is sent back as an answer is refused.
- [ ] The same `seq`, a lower `seq` and an old `epoch` are refused, and the refusal is signed for the `nonce` of the request. A request with a wrong signature changes no state: the next good one passes.
- [ ] The two permits of one test hide the same S, and the two hidden values differ. `Debug` of each secret type prints no secret (test).
- [ ] The comparison of signatures takes constant time (`verify_slice` or the like). `hmac` is a direct dependency; `Cargo.lock` gets no new crate except `lw-meters`; the gate `core-tree` is green.
- [ ] A security review by a reviewer that did not write the code. Its result is in the report. 0718 waits for it.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. No network.

Files you own: `crates/lw-meters/**`, `Cargo.toml`, `Cargo.lock`, `tests/layers.rs`, `docs/ARCHITECTURE.md` (§3.0), `crates/lw-web/src/pairing.rs`, `crates/lw-web/src/pairing/code.rs`, `crates/lw-web/Cargo.toml`, `tasks/0717-*.md`
