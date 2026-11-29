#!/usr/bin/env python3
"""Commit trailer check (task G6; AGENTS.md, "Ways to hurt yourself" 3).

  tools/check-trailers.py BASE..HEAD     check every commit of the range; exit 1 on a violation

Rules, per commit:
  - A change to testdata/golden/*/expect*.json or snapshot*.json needs `Golden-change: <reason>`.
  - A change to tools/size-baseline.json that adds an entry or makes a number larger needs
    `Baseline-change: <reason>`. A smaller number or a removed entry needs nothing.
  - The reason must not be empty. A trailer of the other kind does not count.
  - A merge commit is checked only for what the merge itself introduced: a path whose content
    equals the content in one of the parents came with that parent, and the commits of the range
    already cover it. A conflict resolution that makes new content needs the trailer on the merge.

BASE is the merge-base with master: scripts/ci.sh and the CI job `gates` compute it.
Self-test: python3 tools/test_check_trailers.py. Standard library and git only.
"""
import json
import re
import subprocess
import sys

GOLDEN = re.compile(r"^testdata/golden/.+/(expect|snapshot)[^/]*\.json$")
BASELINE = "tools/size-baseline.json"
GOLDEN_TRAILER = "Golden-change"
BASELINE_TRAILER = "Baseline-change"


class GitError(Exception):
    pass


def git(*args, ok=(0,)):
    p = subprocess.run(["git", "-c", "core.quotepath=off", *args], capture_output=True, text=True)
    if p.returncode not in ok:
        raise GitError(f"git {' '.join(args)}: {p.stderr.strip()}")
    return p.stdout if p.returncode == 0 else None


def commits(rng):
    """(sha, [parents], subject) of the range, oldest first."""
    out = git("log", "--reverse", "--format=%H %P%x09%s", rng)
    result = []
    for line in out.splitlines():
        head, _, subject = line.partition("\t")
        sha, *parents = head.split()
        result.append((sha, parents, subject))
    return result


def trailer(sha, key):
    """The reason of the trailer `key` of a commit, or None when it is missing or empty."""
    message = git("log", "-1", "--format=%B", sha)
    parsed = subprocess.run(["git", "interpret-trailers", "--parse"], input=message,
                            capture_output=True, text=True, check=True).stdout
    for line in parsed.splitlines():
        name, _, value = line.partition(":")
        if name.strip().lower() == key.lower() and value.strip():
            return value.strip()
    return None


def blob(rev, path):
    """The object id of `path` in `rev`, None when the path does not exist there."""
    out = git("rev-parse", "--verify", "--quiet", f"{rev}:{path}", ok=(0, 1))
    return out.strip() if out else None


def new_paths(sha, parents):
    """Paths whose content in this commit equals the content in no parent (all of them for a root)."""
    if not parents:
        return git("diff-tree", "--root", "-r", "--name-only", "--no-commit-id", sha).splitlines()
    union = set()
    for parent in parents:
        union.update(git("diff", "--no-renames", "--name-only", parent, sha).splitlines())
    return sorted(p for p in union if blob(sha, p) not in {blob(q, p) for q in parents})


def numbers(rev, path):
    """Every number of a JSON file as {key path: value}; {} when the file does not exist."""
    text = git("show", f"{rev}:{path}", ok=(0, 128)) if blob(rev, path) else None
    flat = {}

    def walk(node, key):
        if isinstance(node, dict):
            for name, child in node.items():
                walk(child, key + (name,))
        elif isinstance(node, (int, float)) and not isinstance(node, bool):
            flat[key] = node

    if text:
        walk(json.loads(text), ())
    return flat


def grown_entries(sha, parents):
    """Baseline entries that are new or larger than in every parent."""
    after = numbers(sha, BASELINE)
    before = [numbers(p, BASELINE) for p in parents] or [{}]
    return sorted("/".join(k) for k, v in after.items() if all(v > b.get(k, float("-inf")) for b in before))


def violations(sha, parents, subject):
    found = []
    paths = new_paths(sha, parents)
    golden = [p for p in paths if GOLDEN.match(p)]
    if golden and not trailer(sha, GOLDEN_TRAILER):
        found.append(f"changes golden files without a `{GOLDEN_TRAILER}: <reason>` trailer: " + ", ".join(golden))
    if BASELINE in paths:
        grown = grown_entries(sha, parents)
        if grown and not trailer(sha, BASELINE_TRAILER):
            found.append(f"makes {BASELINE} larger without a `{BASELINE_TRAILER}: <reason>` trailer: " + ", ".join(grown))
    return [f"{sha[:10]} {subject}: {text}" for text in found]


def main(argv):
    if len(argv) != 2 or ".." not in argv[1]:
        print(__doc__.split("\n\n")[0], file=sys.stderr)
        return 2
    try:
        todo = commits(argv[1])
        problems = [v for sha, parents, subject in todo for v in violations(sha, parents, subject)]
    except GitError as err:
        print(f"check-trailers: {err}", file=sys.stderr)
        return 2
    for problem in problems:
        print(f"FAIL {problem}")
    print(f"check-trailers: {len(todo)} commit(s) in {argv[1]}, {len(problems)} violation(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
