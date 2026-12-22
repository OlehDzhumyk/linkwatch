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


def prune_profile(profile, own):
    """One folder per package: build/<package>/<hash>/. Gives the number of own packages found."""
    found = [profile / "build" / name for name in own if (profile / "build" / name).is_dir()]
    for p in found:
        remove(p)
    for p in profile.iterdir():
        if p.is_file() or p.name in ("incremental", "examples"):
            remove(p)
    return len(found)


def prune_target(top):
    own = {pkg["name"] for pkg in lock_packages() if "source" not in pkg}
    profiles = {p.parent for pattern in ("*/build", "*/*/build") for p in top.glob(pattern) if p.is_dir()}
    if sum(prune_profile(p, own) for p in sorted(profiles)) == 0:
        # Each target of this workspace holds its crates. When none is found, cargo has a new layout
        # and the prune does nothing: say so. (Cargo 1.100 moved the artefacts; the cache then grew
        # over its cap and was not saved, with only a warning.)
        sys.exit(f"::error::prune.py: no workspace crate in {top}; did cargo change the target layout?")
    for extra in ("nextest", "deb", "rpm", "doc", "tmp", "tools"):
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
