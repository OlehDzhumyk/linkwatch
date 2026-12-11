---
id: 0171
title: Q8: one generated matrix test for the spellings of a secret in the support pack redaction
status: done
priority: p2
size: s
depends:
branch: t3/implement-task-0171
---

## Why

Class "redaction misses a spelling of a secret" (task 0158 correct pass, 2026-12-02). Seen 5
times, each time one more spelling, each time fixed with one hand-picked row:
- task 0140: `password = x`, `"password" : "x"`, `scheme://user:pass@host`, compound keys
  (`api_key`, `x-api-key`), `ssid=My Home WiFi`;
- task 0142: a separator glued to the value (`password =hunter2`, `psk :x`);
- task 0148: `Authorization: Basic <credentials>`;
- task 0155: glued `Authorization:Basic x`, the full `Digest` header value;
- task 0156 item 1: `Authorization= Basic x` is still open.

Highest level that can encode it: a test. A type cannot stop a new spelling of free text from a
router log or a session note. The hand-picked table finds only what a review already found. A
matrix of key, separator, spacing and quote finds the next spelling before the review does.
Model: Sonnet. Kind: tests, plus the fixes the matrix finds (a behaviour change of the redaction only).

## Done when

- [x] A test builds the cross product of: key (`password`, `passwd`, `secret`, `token`,
      `api_key`, `x-api-key`, `psk`, `authorization` with scheme `Bearer`, `Basic`, `Digest`) x
      separator (`=`, `:`, ` =`, ` :`, `= `, `: `, glued to the key, glued to the value) x quote
      (none, `"`, `'`) x level (Standard, Strict). Each case asserts the secret value is gone.
- [x] Control rows assert plain words stay unchanged (`basic setup done`, `the key =5 here`,
      `tokens =5`).
- [x] Every case the matrix finds is fixed in `support_report/redact/paths.rs`, with no `allow`.
      This includes task 0156 item 1: the coordinator then marks that item done.
- [x] The matrix fails on the old code (show the failing cases in the report). The test has no
      wall-clock bound (it is a table).
- [x] CHANGELOG `Unreleased` / Fixed if a leak is fixed. Full CI passes. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0171 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-support-report/src/redact/**`, `CHANGELOG.md`, `tasks/done/0171-*.md`.
