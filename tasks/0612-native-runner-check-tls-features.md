---
id: 0612
title: Platform seam: CI checks lw-tls, cve and alerts on macOS and Windows runners
status: done
priority: p2
size: s
depends: 0495
branch: t3/task-0612
---

## Why

The check `scripts/check-portable.sh` (tasks 0585, 0591, 0602, 0611) runs on Linux, for macOS and Windows. It leaves out `lw-tls` and the features `cve` and `alerts`: from task 0495 on, `lw-tls` uses `ring`, and `ring` compiles C also in `cargo check`. That needs the SDK of the target (ADR 0019). So a Linux-only call in this code goes in, and nobody sees it: `lw-tls`, `cve` (`lw-router`, `lw-web`) and `alerts` (`lw-notify`, `lw-run`). A runner with its own OS has the SDK. Design: `docs/design/platform-seam.md`, section 6. Kind: CI only, no golden change.

## Done when

- [x] A GitHub job runs on a macOS runner and on a Windows runner, each with a fixed version of its image, a time limit and the cargo registry cache of the other jobs (restore only).
- [x] The job runs `cargo check --locked --workspace --all-targets --all-features` for the target of the runner, with `-D warnings`. It leaves out no crate and no feature.
- [x] A `std::os::linux` call in `lw-tls`, one behind `cve` and one behind `alerts` each make the job red on both runners (six results in the report, not committed).
- [x] The report gives the time of each runner; the limit is 10 minutes. The owner knows the cost, if these runners have one for this repository, before the merge. Measured 2026-12-22: macOS 102 s, Windows 109 s; no cost, the repository is public.
- [x] The texts that say "not covered" are correct again: `scripts/check-portable.sh`, `ci.yml`, `scripts/ci.sh`, section 6 of the design. The check on Linux stays: the device CI needs it before a merge.
- [x] Owned files: `.github/workflows/ci.yml`, `scripts/check-portable.sh`, `scripts/ci.sh`, `docs/design/platform-seam.md`, `CHANGELOG.md`

Not in this task: test runs, clippy and a link on macOS or Windows (tasks 0407 and 0408).

## How to check

The GitHub run of the branch or of the merge commit: both runners are green, and the log names `lw-tls` and `ring`.

Rejects: a job with `continue-on-error`; an `--exclude` or a shorter feature list in this job; a removed check on Linux.

Model: Sonnet. Owner-only files: **yes** (`.github/workflows/ci.yml`, `scripts/ci.sh`). The owner permits this change (2026-12-22: "Дозволяю віддалені збірки, і решта речей за рекомендацією").
