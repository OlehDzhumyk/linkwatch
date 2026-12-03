#!/usr/bin/env python3
"""Make a cargo cache small before GitHub CI saves it (.github/workflows/ci.yml).

  python3 -I ops/ci-cache/prune.py target  DIR CAP_MB   # a target directory
  python3 -I ops/ci-cache/prune.py registry DIR CAP_MB  # ~/.cargo/registry

target: removes what the next run builds again anyway: the artefacts of the workspace's own
crates (Cargo.lock entries without `source`), test binaries, incremental data and top-level
outputs. Only the compiled dependencies stay.
registry: removes downloaded .crate files that Cargo.lock does not name, and the unpacked src/.
Both print the size; above CAP_MB they write `save=false` to $GITHUB_OUTPUT, else `save=true`.
"""
import os
import shutil
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def lock_packages():
    with open(ROOT / "Cargo.lock", "rb") as f:
        return tomllib.load(f).get("package", [])


def remove(path):
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    elif path.exists() or path.is_symlink():
        path.unlink()


def size_mb(top):
    total = 0
    for d, _, files in os.walk(top):
        for name in files:
            p = os.path.join(d, name)
            if not os.path.islink(p):
                total += os.path.getsize(p)
    return total // (1024 * 1024)


def is_test_binary(p):
    # Dependencies give .rlib, .rmeta, .d and .so files; an executable with no dot is a test binary.
    return p.is_file() and "." not in p.name and os.access(p, os.X_OK)


def prune_profile(profile, own):
    for name in own:
        for sub, stem in ((".fingerprint", name), ("build", name), ("deps", name), ("deps", "lib" + name)):
            for p in (profile / sub).glob(stem + "-*"):
                remove(p)
    for p in (profile / "deps").glob("*"):
        if is_test_binary(p):
            remove(p)
    for p in profile.iterdir():
        if p.is_file() or p.name in ("incremental", "examples"):
            remove(p)


def prune_target(top):
    own = set()
    for pkg in lock_packages():
        if "source" not in pkg:
            own |= {pkg["name"], pkg["name"].replace("-", "_")}
    for marker in list(top.glob("*/.fingerprint")) + list(top.glob("*/*/.fingerprint")):
        prune_profile(marker.parent, own)
    for extra in ("nextest", "deb", "doc", "tmp", "tools"):
        remove(top / extra)


def prune_registry(top):
    wanted = {f"{p['name']}-{p['version']}.crate" for p in lock_packages() if "source" in p}
    for p in top.glob("cache/*/*.crate"):
        if p.name not in wanted:
            remove(p)
    remove(top / "src")


def main(argv):
    if len(argv) != 4 or argv[1] not in ("target", "registry"):
        print(__doc__, file=sys.stderr)
        return 2
    kind, top, cap = argv[1], Path(argv[2]), int(argv[3])
    if not top.is_dir():
        print(f"{top}: no directory, nothing to save")
        save = False
    else:
        before = size_mb(top)
        (prune_target if kind == "target" else prune_registry)(top)
        after = size_mb(top)
        save = after <= cap
        print(f"{kind} {top}: {before} MB -> {after} MB (cap {cap} MB)")
        if not save:
            print(f"::warning::{kind} cache {after} MB is over the cap of {cap} MB: not saved")
    out = os.environ.get("GITHUB_OUTPUT")
    if out:
        with open(out, "a", encoding="utf-8") as f:
            f.write(f"save={'true' if save else 'false'}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
