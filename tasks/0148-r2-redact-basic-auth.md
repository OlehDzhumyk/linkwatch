---
id: 0148
title: R2: redaction keeps `Authorization: Basic <credentials>` (review of f7b6fa5..90983be)
status: todo
priority: p2
size: xs
depends: 
branch:
---

## Why

`redact/paths.rs` masks the token after `Bearer`, but not after `Basic`. `authorization` is a
weak key, so an empty value after `Authorization:` does not mask the next token. Failing input
(Standard and Strict), for example a router log line or a session note:

    GET /cgi Authorization: Basic dXNlcjpodW50ZXIy

The base64 text (`user:hunter2`) reaches the support pack unchanged.

The perf test `host_name_replacement_is_whole_word_and_linear_in_the_text`
(`redact/tests.rs`) asserts a wall time under 2 s. On a loaded CI host it can fail without a
defect. Count the work instead, or make the input so large that the quadratic version takes
minutes and the linear one milliseconds.

Files: `src/support_report/redact/paths.rs`, `src/support_report/redact/tests.rs` only.

## Done when

- [ ] `Basic` and `Digest` after `Authorization:` (any case, also `"Authorization": "Basic x"`)
      mask the next token, as `Bearer` does. A row for each form in
      `query_secrets_bearer_and_password_are_removed` fails without the fix.
- [ ] A sentence with the plain word `basic` (`basic setup done`) stays unchanged.
- [ ] The linear-time test does not depend on the wall clock of a busy host.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. No golden file changes.
