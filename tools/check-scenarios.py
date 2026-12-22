#!/usr/bin/env python3
"""Scenario tables against tests: every scenario row has a test named after its id, and back.

  tools/check-scenarios.py [ROOT]    exit 1 when an enforced table and its tests disagree

A scenario table that no check reads goes stale: a row says "tested" after the test is gone, or a
test exists for a row that was renamed. Each entry of TABLES names a Markdown document and the test
functions that cover its rows (`fn <prefix><nn>_...` in Rust, `function <prefix><nn>_...` in a UI
test `.mjs`; nn = the id number, two digits). For an enforced table the check fails when:
  - a row has no test function with its prefix and number;
  - a test function with the prefix has no row;
  - the script cannot read a row (see below), or two rows have the same id.
A table that is not enforced yet is only reported (coverage line), so a migration can land in steps.
An entry may name one status to skip. Then the first word of the last cell of a row is its status:
  - a row with the skipped status needs no test (it may have one);
  - a row with another status of STATUSES needs a test;
  - a row with an unknown or empty status fails, with or without a test.

Which rows the script reads (GitHub Markdown tables; code blocks are not read):
  - A scenario table has the first header cell `ID` or `#`, or, for an entry with a status to skip,
    the last header cell `Status`. Each row of it must have the cells of the header and an id that
    the entry permits: a letter of the entry and one or two digits, or an id of its named tests.
  - A table with another header is not a scenario table. If a row starts with an id, a note says so.
  - A line `| <id> | ...` outside a table is an error: a blank line or a bad header cut it off.

Standard library only. Self-test: python3 tools/test_check_scenarios.py.
"""
import re
import sys
from pathlib import Path
from typing import NamedTuple

# Rows with a letter after the number, whose test is not named after the id: id -> (file, function).
ATTRIBUTION_NAMED = {
    "A15b": ("crates/lw-core/src/analyze/tests/host_and_router.rs",
             "a_speed_test_on_one_path_is_own_load_on_every_path_behind_the_same_gateway"),
    "A21b": ("crates/lw-core/src/analyze/attribution_tests/wan_uptime.rs",
             "a_wan_uptime_reset_is_not_a_router_reboot"),
}

# doc, section heading the table starts under ("" = whole file), id letters, test files, fn prefix, enforced,
# optional status to skip (rows with this status need no test; the status of each row is then checked),
# optional named tests (see ATTRIBUTION_NAMED)
TABLES = [
    ("docs/INCIDENT-ATTRIBUTION.md", "## 7. Scenarios", "A", ["crates/lw-core/src/analyze/attribution_tests.rs"], "a", True, None, ATTRIBUTION_NAMED),
    # FAILURE-SCENARIOS ids collide with the ones above (A1..), so its tests use the `fs_` prefix:
    # fn fs_a01_..., fs_b03_... Only a `partial` row needs no test (owner, task 0152): a new `handled`
    # row fails until its test exists.
    # The web UI rows (F5-F7) have their tests in the UI checks (`src/web/ui/test/*.mjs`, task 0152).
    ("docs/FAILURE-SCENARIOS.md", "", "ABCDEF", ["src/**/*.rs", "crates/**/*.rs", "tests/**/*.rs", "src/web/ui/test/*.mjs"], "fs_{l}", True, "partial"),
]

# The statuses that docs/FAILURE-SCENARIOS.md defines at its top.
STATUSES = ("tested", "handled", "partial", "missing")

ID = re.compile(r"([A-Z])([0-9]{1,2})([a-z]?)")
# Looks like an id to a person, also when the script does not permit it: `G1`, `a3`, `A-7`, `A100`.
ID_LIKE = re.compile(r"[A-Za-z][-. ]?[0-9]+[a-z]?")
SEPARATOR_CELL = re.compile(r":?-+:?")
FENCE = re.compile(r" {0,3}(`{3,}(?=[^`]*$)|~{3,})")
LIST_ITEM = re.compile(r" {0,3}([-*+]|[0-9]+[.)])\s")
# A line that ends a table without a blank line: heading, quote, HTML comment, fence, list item, rule.
BLOCK_START = re.compile(r" {0,3}(#{1,6}(\s|$)|>|<!--|`{3}|~{3}|[-*+]\s|[0-9]+[.)]\s|([-*_])(\s*\3){2,}\s*$)")
MAX_SHOWN = 100  # characters of a row in a message: enough to find it, and one line on a terminal


class Row(NamedTuple):
    line: int
    letter: str
    number: int
    suffix: str
    status: str  # first word of the last cell; "" when it has none
    status_cell: str
    whole: bool  # False: the cells do not fit the header, so the status is not known

    @property
    def id(self):
        return f"{self.letter}{self.number}{self.suffix}"


def short(text):
    text = text.strip()
    return text if len(text) <= MAX_SHOWN else text[:MAX_SHOWN] + "…"


def cells(line):
    """The cells of a table line. The first and the last `|` are optional; `\\|` is text."""
    parts = re.split(r"(?<!\\)\|", line.strip())
    if len(parts) > 1 and not parts[0]:
        parts = parts[1:]
    if len(parts) > 1 and not parts[-1]:
        parts = parts[:-1]
    return [p.strip() for p in parts]


def plain(cell):
    """The text of a cell without its Markdown marks: `**A1**`, `[A1](#x)` -> `A1`."""
    return re.sub(r"\]\([^)]*\)|<[^>]*>|[*_`~\[\]]", "", cell).strip()


def first_word(cell):
    """'tested (x), partial (y)' -> 'tested'; '**partial**' and '' -> ''."""
    m = re.match(r"[\w-]+", cell)
    return m.group(0) if m else ""


def visible_lines(text, section, errors):
    """The lines of the document, with "" for each line in a code block or outside `section` (up to
    the next heading of the same level). The index stays the line number - 1. None: no such section."""
    level = section.split(" ")[0] + " "
    inside, found = not section, not section
    fence, fence_line = "", 0
    in_list, after_gap = False, True  # an indented line after a gap is code, but not in a list
    out = []
    for no, raw in enumerate(text.split("\n"), 1):
        line = raw.expandtabs(4)
        m = FENCE.match(line)
        if fence:
            if m and m.group(1).startswith(fence) and line.strip() == m.group(1):
                fence = ""
            out.append("")
            continue
        if m:
            fence, fence_line = m.group(1), no
            out.append("")
            continue
        if section and line.startswith(level):
            inside = not found and line.startswith(section)
            found = found or inside
        code = line.startswith("    ") and after_gap and not in_list
        if line.strip() and not line.startswith("    "):
            in_list = bool(LIST_ITEM.match(line)) or (in_list and line.startswith(" "))
        after_gap = code or not line.strip()
        out.append(line if inside and not code else "")
    if fence:
        errors.append(f"line {fence_line}: a code block starts here and does not end: {fence}")
    return out if found else None


def split_tables(lines):
    """([(header line number, [(line number, line), ...]), ...], [lines outside a table])."""
    tables, loose = [], []
    i = 0
    while i < len(lines):
        head, separator = cells(lines[i]), cells(lines[i + 1]) if i + 1 < len(lines) else []
        is_table = "|" in lines[i] and len(head) == len(separator) and all(map(SEPARATOR_CELL.fullmatch, separator))
        if not is_table:
            loose.append((i + 1, lines[i]))
            i += 1
            continue
        end = i + 2
        while end < len(lines) and lines[end].strip() and not BLOCK_START.match(lines[end]):
            end += 1
        tables.append((i + 1, [(n + 1, lines[n]) for n in range(i + 2, end)]))
        i = end
    return tables, loose


def read_row(no, line, width, letters, named, errors):
    """The Row of a line of a scenario table, or None when its id is not readable."""
    row = cells(line)
    m = ID.fullmatch(row[0])
    if not m or m.group(1) not in letters or (m.group(3) and row[0] not in named):
        why = f"cannot read the id {row[0]!r}" if row[0] else "the id cell is empty"
        errors.append(f"line {no}: {why} (use {', '.join(letters)} and one or two digits): {short(line)}")
        return None
    if len(row) != width:
        errors.append(f"line {no}: the row has {len(row)} cells, the header has {width}: {short(line)}")
    return Row(no, m.group(1), int(m.group(2)), m.group(3), first_word(row[-1]), row[-1], len(row) == width)


def read_rows(text, section, letters, skip=None, named=()):
    """(rows, errors, notes) of the scenario tables, or None when the section is not there."""
    errors, notes, found = [], [], {}
    lines = visible_lines(text, section, errors)
    if lines is None:
        return None
    tables, loose = split_tables(lines)
    for head_no, body in tables:
        head = [plain(c).lower() for c in cells(lines[head_no - 1])]
        if head[0] not in ("id", "#") and not (skip and head[-1] == "status"):
            notes += [f"line {no}: not read, the table at line {head_no} is no scenario table: {short(line)}"
                      for no, line in body if ID_LIKE.fullmatch(plain(cells(line)[0]))]
            continue
        for no, line in body:
            row = read_row(no, line, len(head), letters, named, errors)
            if row and row.id in found:
                errors.append(f"line {no}: the id {row.id} is also at line {found[row.id].line}: {short(line)}")
            elif row:
                found[row.id] = row
    for no, line in loose:
        row = re.sub(r"^(\s|>|[-*+]\s)+", "", line)
        if row.count("|") > 1 and ID_LIKE.fullmatch(plain(cells(row)[0])):
            errors.append(f"line {no}: a scenario row outside a table (no header above it): {short(line)}")
    return list(found.values()), errors, notes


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


def named_test_exists(root, file, function):
    path = root / file
    return path.exists() and re.search(rf"\bfn\s+{function}\b", path.read_text(encoding="utf-8")) is not None


def check_table(root, doc, section, letters, globs, prefix, enforced, skip=None, named=None):
    """Prints the result of one entry of TABLES. True = the check passes."""
    named = named or {}
    path = root / doc
    if not path.exists():
        print(f"{doc}: missing file")
        return False
    result = read_rows(path.read_text(encoding="utf-8"), section, letters, skip, named)
    if result is None:
        print(f"{doc}: section {section!r} not found")
        return False
    found, errors, notes = result
    tests = test_ids(root, globs, prefix, letters)

    def has_test(row):
        return named_test_exists(root, *named[row.id]) if row.suffix else (row.letter, row.number) in tests

    def no_test_label(row):
        return f"{row.id} (line {row.line}{', fn ' + named[row.id][1] if row.suffix else ''})"

    need = [r for r in found if r.whole and (skip is None or r.status != skip)]
    no_test = [r for r in need if not has_test(r)]
    bad_status = [r for r in found if skip and r.whole and r.status not in STATUSES]
    ids = {r.id for r in found}
    no_row = sorted({f"{l}{n}" for l, n in tests} - ids) + sorted(set(named) - ids)
    with_test = sum(map(has_test, found))
    mode = "enforced" if enforced else "report only"
    if skip:
        print(f"{doc}: {len(found)} rows, {with_test} with a test; {len(need)} rows need one "
              f"({mode}, not for rows with status '{skip}')")
    else:
        print(f"{doc}: {len(found)} rows, {with_test} with a test ({mode})")
    for message in notes + errors:
        print(f"  {message}")
    if not enforced:
        return True
    if no_test:
        print(f"  rows without a test fn {prefix}NN_: {', '.join(map(no_test_label, no_test))}")
    if no_row:
        print(f"  tests without a row: {', '.join(no_row)}")
    if bad_status:
        shown = ", ".join(f"{r.id} (line {r.line}: {short(r.status_cell) or 'empty'})" for r in bad_status)
        print(f"  rows with an unknown status (use {', '.join(STATUSES)}): {shown}")
    return not (errors or no_test or no_row or bad_status)


def check(root):
    return 0 if all([check_table(root, *entry) for entry in TABLES]) else 1


if __name__ == "__main__":
    sys.exit(check(Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()))
