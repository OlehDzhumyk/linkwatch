#!/bin/sh
# Install the prebuilt tools that scripts/ci.sh uses: cargo-nextest, typos, cargo-machete,
# zizmor and actionlint. Linux only (x86_64 or aarch64). The image deskd-dev-check is
# shared with other projects, so do not change it: install into your own target volume, where
# ci.sh looks ($CARGO_TARGET_DIR/tools/bin). `scripts/ci.sh --docker` runs this script for you.
# A later run does nothing while the tools are present and this script is unchanged (a stamp
# file holds the checksum of the script, so a new version number installs again).
#   docker run --rm -v "$PWD:/repo:ro" -v lw-target-<task>:/target deskd-dev-check:latest \
#     sh /repo/scripts/install-ci-tools.sh /target/tools/bin
# GitHub CI installs the same versions with taiki-e/install-action (.github/workflows/ci.yml,
# job hygiene); keep the versions in both places equal. cargo-deny comes with the image.
set -eu
dest=${1:-${CARGO_TARGET_DIR:-/target}/tools/bin}

nextest=0.9.152
typos=1.52.2
machete=0.10.1
zizmor=1.33.1
actionlint=1.7.12

# SHA-256 of each archive, from the asset list of its GitHub release.
case "$(uname -m)" in
  aarch64 | arm64)
    arch=aarch64 go=arm64
    nextest_sha=ca1f81a5b86533eb45ab97e0064aa88e925e53aab9a698ca6331a7cad1f85f07
    typos_sha=f2f54b567f5f4688f000f1bf85c585ee22cce3b55befc9418bcdd4c5adc16595
    machete_sha=32271da65eee1b52af60aad7ed34c0466d05b58988fbaeadda510bcef5765282
    zizmor_sha=aa487c792a7cbbe86e4f8dccd3b66de33b3b51813c090aaa0842d7ea08a3fc35
    actionlint_sha=325e971b6ba9bfa504672e29be93c24981eeb1c07576d730e9f7c8805afff0c6 ;;
  x86_64)
    arch=x86_64 go=amd64
    nextest_sha=d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a
    typos_sha=3b13d1291281d39d01822e54035636487a7a0f228e70097899b1e33aeb0e7e93
    machete_sha=785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5
    zizmor_sha=3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43
    actionlint_sha=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 ;;
  *) echo "install-ci-tools: unsupported CPU $(uname -m)" >&2; exit 1 ;;
esac

tools="cargo-nextest typos cargo-machete zizmor actionlint"
stamp=$(cksum <"$0")
current=1
for t in $tools; do [ -x "$dest/$t" ] || current=0; done
if [ "$current" = 1 ] && [ "$(cat "$dest/.install-stamp" 2>/dev/null)" = "$stamp" ]; then
  echo "tools are current in $dest"
  exit 0
fi

mkdir -p "$dest"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# fetch NAME SHA256 URL: download, check the hash, unpack into its own folder, copy the binary NAME.
fetch() {
  name=$1 sha=$2 url=$3
  mkdir "$work/$name"
  curl -fsSL -o "$work/$name.tgz" "$url"
  echo "$sha  $work/$name.tgz" | sha256sum -c - >/dev/null
  tar -xzf "$work/$name.tgz" -C "$work/$name"
  find "$work/$name" -type f -name "$name" -exec cp {} "$dest/" \;
  chmod +x "$dest/$name"
  echo "installed $name"
}

gh=https://github.com
fetch cargo-nextest "$nextest_sha" "$gh/nextest-rs/nextest/releases/download/cargo-nextest-$nextest/cargo-nextest-$nextest-$arch-unknown-linux-gnu.tar.gz"
fetch typos "$typos_sha" "$gh/crate-ci/typos/releases/download/v$typos/typos-v$typos-$arch-unknown-linux-musl.tar.gz"
fetch cargo-machete "$machete_sha" "$gh/bnjbvr/cargo-machete/releases/download/v$machete/cargo-machete-v$machete-$arch-unknown-linux-musl.tar.gz"
fetch zizmor "$zizmor_sha" "$gh/zizmorcore/zizmor/releases/download/v$zizmor/zizmor-$arch-unknown-linux-gnu.tar.gz"
fetch actionlint "$actionlint_sha" "$gh/rhysd/actionlint/releases/download/v$actionlint/actionlint_${actionlint}_linux_$go.tar.gz"
printf '%s\n' "$stamp" >"$dest/.install-stamp"
