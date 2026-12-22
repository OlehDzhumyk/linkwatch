#!/bin/sh
# The whole workspace, tests included, type-checks for one more platform (docs/design/platform-seam.md
# section 6; tasks 0585, 0591): no Linux-only call comes back into portable code. Nothing links or
# runs, so a Linux host or a Mac can do it for each target.
#   sh scripts/check-portable.sh aarch64-apple-darwin
#   sh scripts/check-portable.sh x86_64-pc-windows-msvc
# Fails when the target is not installed (`rustup target add TARGET`). Used by the job "portable" of
# .github/workflows/ci.yml and by scripts/ci.sh, which skips a missing target unless
# CI_PORTABLE_REQUIRED is set.
set -eu
target=${1:?a target, for example aarch64-apple-darwin}
cd "$(dirname "$0")/.."
export RUSTFLAGS="${RUSTFLAGS:--D warnings}"
for features in --all-features --no-default-features; do
  echo "check-portable: $target $features"
  cargo check --locked --all-targets "$features" --target "$target"
done
