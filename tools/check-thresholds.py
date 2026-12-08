#!/usr/bin/env python3
"""Each threshold quoted in docs/INCIDENT-ATTRIBUTION.md must equal its constant (task 0312).

Markers are HTML comments, so a reader does not see them. Put one after the quoted value, and
after the closing backtick when the value is in a code span:

    `[start - 30 s, end + 15 s]`<!--lim: HOST_NEAR_BEFORE_S, HOST_NEAR_AFTER_S-->

A marker with N items covers the last N numbers before it (after the marker before it). Items:

    NAME      a constant of one of CONSTANT_FILES; aliases of other constants are followed.
              `NAME.start` / `NAME.end` for a range. `1-NAME` for a derived share.
    none      the number is not a threshold (an example, a version, a measured fact).
    inline    a threshold that the code writes as a literal: it has no constant to compare.

The suffix of the name gives the unit that the document must use: `_S` (ms, s, min, h: converted),
`_TICKS`, `_PCT` (%), `_DBM`, `_SHARE` / `_RATIO` (a fraction or %), else no unit.

A number with a unit, a decimal fraction or a number after >=, <=, <, > or = needs a marker.
Between `<!--lim-off: reason-->` and `<!--lim-on-->` (worked examples) a number needs no marker;
a marker there is still checked.
Limit: a bare count ("at least 2 tests") is not found without a marker.

    python3 tools/check-thresholds.py [--self-test]
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOC = "docs/INCIDENT-ATTRIBUTION.md"
CONSTANT_FILES = (
    "crates/lw-core/src/analyze/attribution/limits.rs",
    "crates/lw-core/src/analyze/limits.rs",
    "crates/lw-core/src/analyze/stages/windows.rs",
    "crates/lw-core/src/analyze/stages/masking.rs",
    "crates/lw-core/src/classify/limits.rs",
    "crates/lw-model/src/limits.rs",
)

CONST = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+([A-Z][A-Z0-9_]*)\s*:[^=]+=\s*([^;]+);", re.M)
MARKER = re.compile(r"<!--\s*lim:(.*?)-->")
NUMBER = re.compile(
    r"(?<![\w.])(?P<sign>[−+-]?)(?P<value>\d+(?:\.\d+)?)"
    r"(?:(?:[ -]?(?P<unit>%|(?:ms|s|min|h|ticks?|dBm)(?![\w])))|(?![\w]))"
)
COMPARATOR = re.compile(r"[≥≤<>=]\s*$")
SECONDS = {"ms": 0.001, "s": 1.0, "min": 60.0, "h": 3600.0}


def constants(sources):
    """name -> list of right-hand sides, from {path: text}."""
    found = {}
    for text in sources.values():
        for name, expr in CONST.findall(text):
            found.setdefault(name, []).append(expr.strip())
    return found


def value_of(name, found, seen=()):
    """The number of constant `name` (with `.start` / `.end` for a range). Raises ValueError."""
    base, _, part = name.partition(".")
    exprs = found.get(base)
    if not exprs:
        raise ValueError(f"no constant {base} in CONSTANT_FILES")
    if len(exprs) > 1:
        raise ValueError(f"constant {base} is defined {len(exprs)} times: the name is ambiguous")
    expr = exprs[0]
    if part:
        bounds = expr.split("..")
        if part not in ("start", "end") or len(bounds) != 2:
            raise ValueError(f"{base} = {expr} has no .{part}")
        return float(bounds[part == "end"])
    if re.fullmatch(r"-?\d[\d_]*(?:\.\d+)?", expr):
        return float(expr.replace("_", ""))
    alias = re.fullmatch(r"(?:\w+::)*([A-Z][A-Z0-9_]*)", expr)
    if alias and alias.group(1) not in seen:
        return value_of(alias.group(1), found, (*seen, base))
    raise ValueError(f"cannot evaluate {base} = {expr}")


def quoted_value(name, number):
    """The quoted number in the unit of constant `name`. Raises ValueError on a wrong unit."""
    unit, value = number["unit"], float(number["value"])
    base = name.partition(".")[0]
    if base.endswith("_S") and unit in SECONDS:
        return value * SECONDS[unit]
    if base.endswith(("_TICKS", "_PERIODS")) and unit in ("tick", "ticks"):
        return value
    if base.endswith("_PCT") and unit == "%":
        return value
    if base.endswith("_DBM") and unit == "dBm":
        return -value if number["sign"] in ("−", "-") else value
    if base.endswith(("_SHARE", "_RATIO")) and unit in ("%", None):
        return value / 100 if unit == "%" else value
    if not base.endswith(("_S", "_TICKS", "_PERIODS", "_PCT", "_DBM", "_SHARE", "_RATIO")) and unit is None:
        return value
    raise ValueError(f"unit {unit or '(none)'} does not fit {base}")


def check_item(item, number, found):
    """None when `number` equals the item, else the problem."""
    if item in ("none", "inline"):
        return None
    complement = item.startswith("1-")
    name = item[2:] if complement else item
    try:
        want = value_of(name, found)
        got = quoted_value(name, number)
    except ValueError as e:
        return str(e)
    if complement:
        want = 1 - want
    if abs(got - want) > 1e-9:
        return f"the document says {number[0].strip()}, but {item} = {want:g}"
    return None


def check_line(line, found, required):
    """(problems, markers checked, inline thresholds) of one line."""
    problems, checked, inline = [], 0, 0
    start = 0
    for marker in [*MARKER.finditer(line), None]:
        segment = line[start : marker.start() if marker else len(line)]
        numbers = list(NUMBER.finditer(segment))
        items = [i.strip() for i in marker.group(1).split(",")] if marker else []
        if len(items) > len(numbers):
            problems.append(f"marker {marker.group(0)} has {len(items)} items but {len(numbers)} numbers before it")
            items = items[: len(numbers)]
        split = len(numbers) - len(items)
        for n in numbers[:split]:
            if required and (n["unit"] or "." in n["value"] or COMPARATOR.search(segment[: n.start()])):
                problems.append(f"{n[0].strip()!r} has no marker")
        for item, n in zip(items, numbers[split:]):
            problem = check_item(item, n, found)
            if problem:
                problems.append(problem)
            checked += item not in ("none", "inline")
            inline += item == "inline"
        if marker:
            start = marker.end()
    return problems, checked, inline


def check(text, found):
    """(["line N: problem"], markers checked, inline thresholds) of the document."""
    problems, checked, inline, off = [], 0, 0, 0
    for number, line in enumerate(text.splitlines(), 1):
        if "<!--lim-off" in line:
            off = number
        elif "<!--lim-on" in line:
            off = 0
        else:
            found_problems, c, i = check_line(line, found, required=not off)
            problems += [f"line {number}: {p}" for p in found_problems]
            checked, inline = checked + c, inline + i
    if off:
        problems.append(f"line {off}: <!--lim-off--> without <!--lim-on-->")
    return problems, checked, inline


SELF_TEST_SOURCE = """
pub(super) const WAIT_S: f64 = 2.0;
pub const LONG_WAIT_S: f64 = 7200.0;
const RATIO_SHARE: f64 = 0.5;
pub(super) const ALIAS_TICKS: f64 = crate::a::limits::BASE_TICKS;
pub const BASE_TICKS: f64 = 1.5;
const WEAK_DBM: f64 = -75.0;
const HOURS: std::ops::Range<usize> = 18..24;
"""
# (document line, passes)
SELF_TEST = (
    ("waits 2 s<!--lim: WAIT_S-->", True),
    ("waits 3 s<!--lim: WAIT_S-->", False),
    ("waits 2000 ms<!--lim: WAIT_S-->", True),
    ("every 2 h<!--lim: LONG_WAIT_S-->", True),
    ("2 ticks<!--lim: WAIT_S-->", False),
    ("50 %<!--lim: RATIO_SHARE--> or 0.5<!--lim: RATIO_SHARE-->", True),
    ("5 %<!--lim: RATIO_SHARE-->", False),
    ("`x > 0.5`<!--lim: 1-RATIO_SHARE-->", True),
    ("1.5 ticks<!--lim: ALIAS_TICKS-->", True),
    ("signal −75 dBm<!--lim: WEAK_DBM-->", True),
    ("signal 75 dBm<!--lim: WEAK_DBM-->", False),
    ("(18-24 local)<!--lim: HOURS.start, HOURS.end-->", True),
    ("an outage of 40 s<!--lim: none--> and 2 s<!--lim: WAIT_S-->", True),
    ("a new limit of 9 s", False),
    ("2 s<!--lim: NO_SUCH_S-->", False),
    ("2 s<!--lim: WAIT_S, WAIT_S-->", False),
    ("<!--lim-off: example-->\nran for 9 s\n<!--lim-on-->", True),
    ("<!--lim-off: example-->\n3 s<!--lim: WAIT_S-->\n<!--lim-on-->", False),
    ("<!--lim-off: example-->", False),
)


def self_test():
    found = constants({"t.rs": SELF_TEST_SOURCE})
    wrong = [line for line, passes in SELF_TEST if (not check(line, found)[0]) != passes]
    for line in wrong:
        print(f"check-thresholds self-test: wrong result for: {line}")
    return not wrong


def main(argv):
    if "--self-test" in argv and not self_test():
        return 1
    found = constants({p: (ROOT / p).read_text(encoding="utf-8") for p in CONSTANT_FILES})
    problems, checked, inline = check((ROOT / DOC).read_text(encoding="utf-8"), found)
    for p in problems:
        print(f"{DOC}: {p}")
    if problems:
        return 1
    if not checked:
        print(f"{DOC}: no marker found")
        return 1
    print(f"check-thresholds: {checked} quoted thresholds equal their constants; {inline} have no constant")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
