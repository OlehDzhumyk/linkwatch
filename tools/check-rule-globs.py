#!/usr/bin/env python3
"""Coverage check for the ast-grep core rules (task G12; rules/README.md).

  tools/check-rule-globs.py [ROOT]     exit 1 when a core rule checks nothing or misses a core file

A rule whose `files` globs match no file passes `ast-grep scan` silently: after a move (the
workspace split W1..W11) the core would go unchecked and CI would stay green. Fails when:
  - a `core-*` rule matches no file after its `ignores`;
  - a core module of the root crate (classify, analyze, verdict, compare) has no file under src/,
    or a core crate (lw-model) has no file under crates/<name>/src/;
  - a non-test core file is not checked by every purity rule (core-no-clock, -fs, ...);
  - a non-test core file of the root crate is checked by no rule of the core-no-upward-import
    family (base + debt); a core crate needs none, its Cargo.toml has no upward dependency;
  - a root-crate core file one level below the crate root is not in -super1, or one two levels
    below is in neither -super2 nor -super2-mod (where `super::` reaches the root depends on the depth).
A single glob that matches nothing (`src/compare/**`, kept for a later move) is only listed.

Globs follow ast-grep: `*` also matches `/`, `{a,b}` is a choice. Standard library only.
Self-test: python3 tools/test_check_rule_globs.py.
"""
import fnmatch
import re
import sys
from pathlib import Path

# Core modules still in the root crate (src/), and core crates already split out (crates/<name>/src/).
CORE_MODULES = ("classify", "analyze", "verdict", "compare")
CORE_CRATES = ("lw-model",)
TEST_GLOBS = ("**/tests.rs", "**/*_tests.rs", "**/tests/**", "**/test_util.rs")
UPWARD = "core-no-upward-import"


def expand(glob):
    """`src/{a,b}/x` -> [`src/a/x`, `src/b/x`] (nested braces too)."""
    m = re.search(r"\{([^{}]*)\}", glob)
    if not m:
        return [glob]
    return [g for alt in m.group(1).split(",") for g in expand(glob[: m.start()] + alt + glob[m.end():])]


def matches(path, globs):
    return any(fnmatch.fnmatchcase(path, g) for glob in globs for g in expand(glob))


def parse_rules(text):
    """[{id, files, ignores}] of a rule file (several documents split by `---`). Only the top-level
    keys `id`, `files` and `ignores` are read; list items are `  - value` lines."""
    rules = []
    for doc in re.split(r"(?m)^---\s*$", text):
        rule, key = {"files": [], "ignores": []}, None
        for line in doc.splitlines():
            if re.match(r"^\S", line):
                name, _, value = line.partition(":")
                key = name.strip()
                if key == "id":
                    rule["id"] = value.strip()
            elif key in ("files", "ignores") and re.match(r"^\s+-\s", line):
                item = line.split("-", 1)[1].split(" #", 1)[0].strip().strip("\"'")
                rule[key].append(item)
        if "id" in rule:
            rules.append(rule)
    return rules


def depth(path):
    """Module levels below the crate root: src/classify.rs and src/analyze/mod.rs are 1."""
    parts = Path(path).relative_to("src").parts
    return len(parts) - (1 if parts[-1] == "mod.rs" else 0)


def problems(root):
    root = Path(root)
    files = sorted(p.relative_to(root).as_posix() for top in ("src", "crates") for p in (root / top).rglob("*.rs"))
    rules = [r for f in sorted((root / "rules").glob("*.yml")) for r in parse_rules(f.read_text(encoding="utf-8"))]
    rules = [r for r in rules if r["id"].startswith("core-")]
    found, empty, checked = [], {}, {}
    for r in rules:
        hit = {p for p in files if matches(p, r["files"]) and not matches(p, r["ignores"])}
        checked[r["id"]] = hit
        if not hit:
            found.append(f"{r['id']}: its `files` globs match no file (after `ignores`); update them to the new paths")
        for glob in r["files"]:
            if not any(matches(p, [glob]) for p in files):
                empty.setdefault(glob, []).append(r["id"])
    notes = [f"glob {g} matches no file yet ({len(ids)} rule(s))" for g, ids in empty.items()]
    core = [p for p in files if re.match(rf"^src/({'|'.join(CORE_MODULES)})(\.rs$|/)", p)]
    for module in CORE_MODULES:
        if not any(re.match(rf"^src/{module}(\.rs$|/)", p) for p in core):
            found.append(f"core module {module} has no file under src/; update the rule globs and CORE_MODULES")
    for crate in CORE_CRATES:
        if not any(p.startswith(f"crates/{crate}/src/") for p in files):
            found.append(f"core crate {crate} has no file under crates/{crate}/src/; update the rule globs and CORE_CRATES")
    in_crates = [p for p in files if any(p.startswith(f"crates/{c}/src/") for c in CORE_CRATES)]
    core = [p for p in core if not matches(p, TEST_GLOBS)]
    in_crates = [p for p in in_crates if not matches(p, TEST_GLOBS)]
    for p in in_crates:
        for i, s in checked.items():
            if not i.startswith(UPWARD) and p not in s:
                found.append(f"{p}: not checked by {i}")
    upward = {i: s for i, s in checked.items() if i.startswith(UPWARD)}
    family = set().union(*[s for i, s in upward.items() if i == UPWARD or i.startswith(UPWARD + "-debt-")] or [set()])
    super1 = upward.get(UPWARD + "-super1", set())
    super2 = upward.get(UPWARD + "-super2", set()) | upward.get(UPWARD + "-super2-mod", set())
    for p in core:
        for i, s in checked.items():
            if not i.startswith(UPWARD) and p not in s:
                found.append(f"{p}: not checked by {i}")
        if p not in family:
            found.append(f"{p}: not checked by {UPWARD} or a debt rule")
        if depth(p) == 1 and p not in super1:
            found.append(f"{p}: one level below the crate root, not checked by {UPWARD}-super1")
        if depth(p) == 2 and p not in super2:
            found.append(f"{p}: two levels below the crate root, not checked by {UPWARD}-super2 or -super2-mod")
    return found, notes, len(rules), len(core) + len(in_crates)


def main(argv):
    root = argv[1] if len(argv) > 1 else Path(__file__).resolve().parent.parent
    found, notes, n_rules, n_core = problems(root)
    for note in notes:
        print(f"note: {note}")
    for problem in found:
        print(f"FAIL {problem}")
    print(f"check-rule-globs: {n_rules} core rule(s), {n_core} non-test core file(s), {len(found)} problem(s)")
    return 1 if found or not n_rules else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
