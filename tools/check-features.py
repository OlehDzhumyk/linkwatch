#!/usr/bin/env python3
"""Each extension feature of the root reaches every workspace member that has it (task 0264).

The root Cargo.toml turns an extension feature (`router-audit`, `cve`, `alerts`) on in its members.
When such a forward is missing, the build can still compile: it only has less code. So this check
asks `cargo tree` which features the binary gives each member. It compiles nothing.

The features are all features of the root package but `default`. The members and their features
come from the manifests (`cargo metadata`), so a new member with such a feature needs no edit here.
No member may lack the forward: a feature that the binary never turns on is dead code in a release.

    python3 tools/check-features.py [--self-test]
"""
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BINARY = "linkwatch"
# One line of `cargo tree --prefix none --format '{p}|{f}'`: `lw-web v1.1.1 (path)|cve,ts (*)`.
LINE = re.compile(r"(?P<name>[\w-]+) v\d[^|]*\|(?P<features>[^\s|]*)(?: \(\*\))?")


def cargo(*args):
    """The output of a cargo command. Its errors go to the log, and a failure stops the check."""
    # CI sets CARGO_TERM_COLOR=always; the output is parsed here.
    env = {**os.environ, "CARGO_TERM_COLOR": "never"}
    run = subprocess.run(["cargo", *args], cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True, check=False)
    if run.returncode:
        sys.exit(f"FAIL: cargo {args[0]} ended with status {run.returncode}")
    return run.stdout


def tree_of(feature):
    # No dev-dependencies (`-e normal`): they could turn a feature on that the binary does not have.
    return cargo("tree", "--locked", "-p", BINARY, "--no-default-features", "--features", feature,
                 "-e", "normal", "--prefix", "none", "--format", "{p}|{f}")


def features_in(tree):
    """package -> features that it has on every line of `tree`. Raises ValueError on an unknown line."""
    found = {}
    for line in tree.splitlines():
        match = LINE.fullmatch(line)
        if not match:
            raise ValueError(f"unknown line in the output of cargo tree: {line!r}")
        features = set(match["features"].split(","))
        name = match["name"]
        found[name] = found[name] & features if name in found else features
    return found


def check(members, tree_of_feature):
    """(problems, forwards checked) for members (name -> its features) and feature -> cargo tree output."""
    extensions = sorted(set(members.get(BINARY, ())) - {"default"})
    if not extensions:
        return [f"{BINARY} has no extension feature in its manifest"], 0
    problems, checked = [], 0
    for feature in extensions:
        holders = sorted(m for m, features in members.items() if feature in features and m != BINARY)
        if not holders:
            problems.append(f"feature {feature}: no member has a feature of this name")
            continue
        try:
            found = features_in(tree_of_feature(feature))
        except ValueError as e:
            problems.append(f"feature {feature}: {e}")
            continue
        if feature not in found.get(BINARY, ()):
            problems.append(f"feature {feature}: cargo tree does not show it on {BINARY}")
            continue
        for member in holders:
            checked += 1
            if feature not in found.get(member, ()):
                problems.append(f"feature {feature} does not reach {member}: add {member}/{feature} to a forward")
    return problems, checked


SELF_TEST_MEMBERS = {BINARY: ["default", "x"], "lw-a": ["x"], "lw-b": ["x", "ts"], "lw-c": ["ts"]}
SELF_TEST_TREE = """linkwatch v1.0.0 (/src)|x
lw-a v1.0.0 (/src/crates/lw-a)|x
serde v1.0.229|default,derive
lw-c v1.0.0 (/src/crates/lw-c)|
lw-b v1.0.0 (/src/crates/lw-b)|ts,x
lw-a v1.0.0 (/src/crates/lw-a)|x (*)"""
# (members, text to replace in the tree, new text, part of the only problem or None)
SELF_TEST = (
    (SELF_TEST_MEMBERS, "", "", None),
    (SELF_TEST_MEMBERS, "lw-a)|x", "lw-a)|", "feature x does not reach lw-a"),
    (SELF_TEST_MEMBERS, "|ts,x", "|ts", "feature x does not reach lw-b"),
    (SELF_TEST_MEMBERS, "|ts,x", "|ts,x2", "feature x does not reach lw-b"),
    (SELF_TEST_MEMBERS, "lw-a)|x (*)", "lw-a)| (*)", "feature x does not reach lw-a"),
    (SELF_TEST_MEMBERS, "lw-b v", "other v", "feature x does not reach lw-b"),
    (SELF_TEST_MEMBERS, "(/src)|x", "(/src)|", "does not show it on linkwatch"),
    (SELF_TEST_MEMBERS, SELF_TEST_TREE, "", "does not show it on linkwatch"),
    (SELF_TEST_MEMBERS, "|default,derive", " default,derive", "unknown line"),
    ({**SELF_TEST_MEMBERS, "lw-new": ["x"]}, "", "", "feature x does not reach lw-new"),
    ({BINARY: ["default", "x"], "lw-a": ["y"]}, "", "", "no member has a feature of this name"),
    ({BINARY: ["default"], "lw-a": ["x"]}, "", "", "no extension feature"),
)


def self_test():
    passed = True
    for number, (members, old, new, want) in enumerate(SELF_TEST, 1):
        tree = SELF_TEST_TREE.replace(old, new) if old else SELF_TEST_TREE
        problems, _ = check(members, lambda _feature, tree=tree: tree)
        if (problems != []) if want is None else (len(problems) != 1 or want not in problems[0]):
            print(f"check-features self-test: row {number}: want {want!r}, got {problems}")
            passed = False
    return passed


def main(argv):
    if "--self-test" in argv and not self_test():
        return 1
    metadata = json.loads(cargo("metadata", "--locked", "--no-deps", "--format-version", "1"))
    members = {p["name"]: list(p["features"]) for p in metadata["packages"]}
    problems, checked = check(members, tree_of)
    for p in problems:
        print(f"FAIL: {p}")
    if problems:
        return 1
    print(f"check-features: ok ({checked} pairs of extension feature and member, all forwarded)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
