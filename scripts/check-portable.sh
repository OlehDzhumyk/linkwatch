#!/bin/sh
# The workspace, tests included, type-checks for one more platform (docs/design/platform-seam.md
# section 6; tasks 0585, 0591): no Linux-only call comes back into portable code. Nothing links or
# runs, so a Linux host or a Mac can do it for each target.
# Left out: `lw-tls` and the code behind the features `cve` and `alerts`, which need it. The job
# "native" of .github/workflows/ci.yml checks them on macOS and Windows runners (task 0612).
#   sh scripts/check-portable.sh aarch64-apple-darwin
#   sh scripts/check-portable.sh x86_64-pc-windows-msvc
# Fails when the target is not installed (`rustup target add TARGET`). Used by the job "portable" of
# .github/workflows/ci.yml and by scripts/ci.sh, which skips a missing target unless
# CI_PORTABLE_REQUIRED is set.
set -eu
target=${1:?a target, for example aarch64-apple-darwin}
cd "$(dirname "$0")/.."
export RUSTFLAGS="${RUSTFLAGS:--D warnings}"
# lw-tls and the features that need it (cve, alerts) are left out: `ring` compiles C also in
# `cargo check`, and that needs the SDK of the target (ADR 0019).
check() {
  echo "check-portable: $target $*"
  cargo check --locked --workspace --exclude lw-tls --all-targets --no-default-features "$@" --target "$target"
}
check --features linkwatch/router-audit,lw-core/clap,lw-core/test-util,lw-model/test-util,lw-store/test-util,lw-web/ts
check
