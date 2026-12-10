#!/usr/bin/env python3
"""Scenario tables against tests: every scenario row has a test named after its id, and back.

  tools/check-scenarios.py [ROOT]    exit 1 when an enforced table and its tests disagree

A scenario table that no check reads goes stale: a row says "tested" after the test is gone, or a
test exists for a row that was renamed. Each entry of TABLES names a Markdown table (rows start
with `| <ID> |`) and the test functions that cover it (`fn <prefix><nn>_...` in Rust,
`function <prefix><nn>_...` in a UI test `.mjs`; nn = the id number, two digits). For an enforced table the check fails when:
  - a row has no test function with its prefix and number;
  - a test function with the prefix has no row.
A table that is not enforced yet is only reported (coverage line), so a migration can land in steps.
An entry may add a status filter (a word searched in the last column of a row): only the rows that
match must have a test. A row that does not match may have one too; a test never needs a match.

Standard library only. Self-test: python3 tools/test_check_scenarios.py.
"""
import re
import sys
from pathlib import Path

# doc, section heading the table starts under ("" = whole file), id letters, test files, fn prefix, enforced,
# optional status filter (a word in the last column: only the rows with it need a test)
TABLES = [
    ("docs/INCIDENT-ATTRIBUTION.md", "## 7. Scenarios", "A", ["crates/lw-core/src/analyze/attribution_tests.rs"], "a", True),
    # FAILURE-SCENARIOS ids collide with the ones above (A1..), so its tests use the `fs_` prefix:
    # fn fs_a01_..., fs_b03_... Enforced for the rows whose status says `tested`; `handled` rows
    # get a test in follow-up tasks (0152 and on), then the filter goes away.
    # The web UI rows (F5-F7) have their tests in the UI checks (`src/web/ui/test/*.mjs`, task 0152).
    ("docs/FAILURE-SCENARIOS.md", "", "ABCDEF", ["src/**/*.rs", "crates/**/*.rs", "tests/**/*.rs", "src/web/ui/test/*.mjs"], "fs_{l}", True, "tested"),
]

ROW = re.compile(r"^\|\s*([A-Z])(\d{1,2})\s*\|")


def rows(text, section, letters, status=None):
    """Ids like ('A', 7) from table rows, under `section` until the next heading of the same level.
    With `status`, only rows whose last cell contains that word."""
    if section:
        start = text.find(section)
        if start < 0:
            return None
        level = section.split(" ")[0]
        end = text.find("\n" + level + " ", start + len(section))
        text = text[start:end if end > 0 else len(text)]
    out = []
    for line in text.splitlines():
        m = ROW.match(line)
        if m and m.group(1) in letters:
            last_cell = line.rstrip().rstrip("|").rsplit("|", 1)[-1]
            if status is None or re.search(r"\b" + re.escape(status) + r"\b", last_cell):
                out.append((m.group(1), int(m.group(2))))
    return out


def test_ids(root, globs, prefix, letters):
    """Ids covered by test functions: `fn a07_x` -> ('A', 7); `fn fs_b03_x` -> ('B', 3);
    `function fs_f05_x` (a UI test) -> ('F', 5)."""
    found = set()
    for g in globs:
        for f in root.glob(g):
            text = f.read_text(encoding="utf-8", errors="replace")
            for letter in letters:
                p = prefix.replace("{l}", letter.lower())
                for m in re.finditer(r"\b(?:fn|function)\s+" + re.escape(p) + r"(\d{2})_", text):
                    found.add((letter, int(m.group(1))))
    return found


def check(root):
    failed = False
    for doc, section, letters, globs, prefix, enforced, *rest in TABLES:
        status = rest[0] if rest else None
        path = root / doc
        if not path.exists():
            print(f"{doc}: missing file")
            failed = True
            continue
        text = path.read_text(encoding="utf-8")
        all_ids = rows(text, section, letters)
        ids = rows(text, section, letters, status)
        if ids is None:
            print(f"{doc}: section {section!r} not found")
            failed = True
            continue
        tests = test_ids(root, globs, prefix, letters)
        no_test = [f"{l}{n}" for l, n in ids if (l, n) not in tests]
        no_row = sorted(f"{l}{n}" for l, n in tests - set(all_ids))
        mode = "enforced" if enforced else "report only"
        if status:
            mode += f" for rows with '{status}'"
            with_test = len([i for i in all_ids if i in tests])
            print(f"{doc}: {len(all_ids)} rows, {with_test} with a test; {len(ids)} rows need one ({mode})")
        else:
            print(f"{doc}: {len(ids)} rows, {len(ids) - len(no_test)} with a test ({mode})")
        if enforced and (no_test or no_row):
            failed = True
            if no_test:
                print(f"  rows without a test fn {prefix}NN_: {', '.join(no_test)}")
            if no_row:
                print(f"  tests without a row: {', '.join(no_row)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(check(Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()))
