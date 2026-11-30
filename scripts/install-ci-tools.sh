#!/bin/sh
# Install the prebuilt tools that scripts/ci.sh uses: cargo-nextest, typos, cargo-machete,
# zizmor, actionlint and ast-grep. Linux only (x86_64 or aarch64). The image deskd-dev-check is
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

typos=1.52.2
machete=0.10.1
zizmor=1.33.1
actionlint=1.7.12
astgrep=0.51.3

case "$(uname -m)" in
  aarch64 | arm64) arch=aarch64 go=arm64 nextest=linux-arm actionlint_sha=325e971b6ba9bfa504672e29be93c24981eeb1c07576d730e9f7c8805afff0c6 astgrep_sha=5b44fd68e78744934b359b07badce347d4197ed50b341d50f1f99d056ecedb08 ;;
  x86_64) arch=x86_64 go=amd64 nextest=linux actionlint_sha=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 astgrep_sha=22803eb0c5bf83164fb7fd76d4721d355ecf0c8466ef47342c1ec7d80897ca47 ;;
  *) echo "install-ci-tools: unsupported CPU $(uname -m)" >&2; exit 1 ;;
esac

tools="cargo-nextest typos cargo-machete zizmor actionlint ast-grep"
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

# fetch NAME URL [SHA256]: download, check the hash when given, unpack into its own folder, copy the binary NAME.
fetch() {
  name=$1 url=$2 sha=${3:-}
  mkdir "$work/$name"
  curl -fsSL -o "$work/$name.tgz" "$url"
  if [ -n "$sha" ]; then echo "$sha  $work/$name.tgz" | sha256sum -c - >/dev/null; fi
  tar -xzf "$work/$name.tgz" -C "$work/$name"
  find "$work/$name" -type f -name "$name" -exec cp {} "$dest/" \;
  chmod +x "$dest/$name"
  echo "installed $name"
}

fetch cargo-nextest "https://get.nexte.st/latest/$nextest"
fetch typos "https://github.com/crate-ci/typos/releases/download/v$typos/typos-v$typos-$arch-unknown-linux-musl.tar.gz"
fetch cargo-machete "https://github.com/bnjbvr/cargo-machete/releases/download/v$machete/cargo-machete-v$machete-$arch-unknown-linux-musl.tar.gz"
fetch zizmor "https://github.com/zizmorcore/zizmor/releases/download/v$zizmor/zizmor-$arch-unknown-linux-gnu.tar.gz"
fetch actionlint "https://github.com/rhysd/actionlint/releases/download/v$actionlint/actionlint_${actionlint}_linux_$go.tar.gz" "$actionlint_sha"

# ast-grep (core purity rules, task G5) comes as a zip with `ast-grep` and `sg`; take only `ast-grep`
# (`sg` would shadow the system command of that name). Keep the version equal to job gates in ci.yml.
curl -fsSL -o "$work/ast-grep.zip" "https://github.com/ast-grep/ast-grep/releases/download/$astgrep/app-$arch-unknown-linux-gnu.zip"
echo "$astgrep_sha  $work/ast-grep.zip" | sha256sum -c - >/dev/null
python3 -I -c 'import sys,zipfile; zipfile.ZipFile(sys.argv[1]).extract("ast-grep", sys.argv[2])' "$work/ast-grep.zip" "$dest"
chmod +x "$dest/ast-grep"
echo "installed ast-grep"
printf '%s\n' "$stamp" >"$dest/.install-stamp"
