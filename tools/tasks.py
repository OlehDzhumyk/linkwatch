#!/usr/bin/env python3
"""Task files: one Markdown file per task in tasks/ (format: tasks/README.md).

  tools/tasks.py list [--status S]   the tasks, sorted by id
  tools/tasks.py next                the highest priority todo task whose depends are all done
  tools/tasks.py check               validate the files; exit 1 on an error (CI)

`check` also fails on a line that matches .git/info/privacy-patterns (the same file as
tools/privacy-check.sh). Self-test: python3 tools/test_tasks.py. Standard library only.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
STATUSES = ("todo", "doing", "blocked", "done")
PRIORITIES = ("p0", "p1", "p2", "p3")
SIZES = ("xs", "s", "m", "l")
FIELDS = ("id", "title", "status", "priority", "size", "depends", "branch")
SECTIONS = ("Why", "Done when", "How to check")
NAME_RE = re.compile(r"^(\d{4})-[a-z0-9]+(-[a-z0-9]+)*\.md$")
BOX_RE = re.compile(r"^\s*- \[( |x)\] ", re.M)


class Task:
    def __init__(self, path, fields, body):
        self.path, self.fields, self.body = path, fields, body
        self.id = fields.get("id", "")
        self.status = fields.get("status", "")
        self.depends = [d for d in re.split(r"[,\s]+", fields.get("depends", "")) if d]

    @property
    def rank(self):
        priority = self.fields.get("priority", "")
        return (PRIORITIES.index(priority) if priority in PRIORITIES else len(PRIORITIES), self.id)


def task_files(root):
    """Task files in tasks/ and tasks/done/; the README is not a task."""
    files = list(root.glob("*.md")) + list((root / "done").glob("*.md"))
    return sorted(f for f in files if f.name != "README.md")


def split_front(text):
    """Returns (front matter lines, body) or (None, text) when there is no front matter."""
    lines = text.split("\n")
    if not lines or lines[0].strip() != "---":
        return None, text
    for end in range(1, len(lines)):
        if lines[end].strip() == "---":
            return lines[1:end], "\n".join(lines[end + 1:])
    return None, text


def parse(path):
    """Returns (Task or None, errors)."""
    front, body = split_front(path.read_text(encoding="utf-8"))
    if front is None:
        return None, [f"{path.name}: no front matter between '---' lines"]
    fields, errors = {}, []
    for line in front:
        key, sep, value = line.partition(":")
        key = key.strip()
        if not sep:
            errors.append(f"{path.name}: front matter line without ':': {line!r}")
        elif key not in FIELDS:
            errors.append(f"{path.name}: unknown field '{key}'")
        elif key in fields:
            errors.append(f"{path.name}: field '{key}' twice")
        else:
            fields[key] = value.strip()
    return Task(path, fields, body), errors


def field_errors(task):
    name, f = task.path.name, task.fields
    errors = [f"{name}: missing field '{k}'" for k in FIELDS if k not in f]
    for key, allowed in (("status", STATUSES), ("priority", PRIORITIES), ("size", SIZES)):
        if key in f and f[key] not in allowed:
            errors.append(f"{name}: {key} '{f[key]}' is not one of {', '.join(allowed)}")
    match = NAME_RE.match(name)
    if not match:
        errors.append(f"{name}: file name must be NNNN-slug.md (lower case, hyphens)")
    elif f.get("id") != match.group(1):
        errors.append(f"{name}: id '{f.get('id')}' differs from the file name")
    if not f.get("title"):
        errors.append(f"{name}: empty title")
    for dep in task.depends:
        if not re.fullmatch(r"\d{4}", dep):
            errors.append(f"{name}: depends entry '{dep}' is not a four-digit id")
    return errors


def body_errors(task):
    name = task.path.name
    heads = set(re.findall(r"^## (.+?)\s*$", task.body, re.M))
    errors = [f"{name}: missing section '## {s}'" for s in SECTIONS if s not in heads]
    section = re.search(r"^## Done when\s*$(.*?)(?=^## |\Z)", task.body, re.M | re.S)
    boxes = BOX_RE.findall(section.group(1)) if section else []
    if section and not boxes:
        errors.append(f"{name}: 'Done when' has no checkbox line '- [ ] ...'")
    if task.status == "done" and " " in boxes:
        errors.append(f"{name}: status is done but a 'Done when' box is not checked")
    return errors


def cycle_errors(tasks):
    """Finds a depends cycle by depth-first search; one error per cycle found."""
    graph = {t.id: [d for d in t.depends if d in {u.id for u in tasks}] for t in tasks}
    state, errors = {}, []

    def visit(node, trail):
        state[node] = 1
        for dep in graph[node]:
            if state.get(dep) == 1:
                errors.append("depends cycle: " + " -> ".join(trail[trail.index(dep):] + [dep]))
            elif dep not in state:
                visit(dep, trail + [dep])
        state[node] = 2

    for node in sorted(graph):
        if node not in state:
            visit(node, [node])
    return errors


def graph_errors(tasks):
    errors, seen = [], {}
    for t in tasks:
        if t.id in seen:
            errors.append(f"{t.path.name}: id {t.id} is also in {seen[t.id]}")
        seen[t.id] = t.path.name
    for t in tasks:
        for dep in t.depends:
            if dep == t.id:
                errors.append(f"{t.path.name}: depends on itself")
            elif dep not in seen:
                errors.append(f"{t.path.name}: depends on unknown id {dep}")
    return errors + cycle_errors(tasks)


def privacy_patterns():
    """Extended regexes from .git/info/privacy-patterns (case-insensitive), if the file exists."""
    try:
        out = subprocess.run(["git", "rev-parse", "--git-path", "info/privacy-patterns"], cwd=REPO,
                             capture_output=True, text=True, check=True).stdout.strip()
        lines = (REPO / out).read_text(encoding="utf-8").splitlines()
    except (OSError, subprocess.CalledProcessError):
        return []
    patterns = []
    for line in lines:
        if line.strip() and not line.lstrip().startswith("#"):
            try:
                patterns.append(re.compile(line, re.I))
            except re.error:
                pass
    return patterns


def privacy_errors(root, patterns):
    files = list(root.rglob("*.md")) + [f for f in [root.parent / "HANDOFF.md"] if f.exists()]
    errors = []
    for f in sorted(files):
        for number, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            if any(p.search(line) for p in patterns):
                errors.append(f"{f.name}:{number}: line matches a privacy pattern (text hidden)")
    return errors


def load(root):
    tasks, errors = [], []
    for path in task_files(root):
        task, found = parse(path)
        errors += found
        if task:
            tasks.append(task)
            errors += field_errors(task) + body_errors(task)
    return tasks, errors


def check(root, patterns):
    tasks, errors = load(root)
    return errors + graph_errors(tasks) + privacy_errors(root, patterns)


def next_task(tasks):
    """The todo task with the best priority whose depends are all done; the lowest id breaks ties."""
    done = {t.id for t in tasks if t.status == "done"}
    ready = [t for t in tasks if t.status == "todo" and all(d in done for d in t.depends)]
    return min(ready, key=lambda t: t.rank) if ready else None


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dir", type=Path, default=REPO / "tasks", help="the tasks directory")
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list").add_argument("--status", choices=STATUSES)
    sub.add_parser("next")
    sub.add_parser("check")
    args = parser.parse_args(argv)
    if args.cmd == "check":
        errors = check(args.dir, privacy_patterns())
        print("\n".join(errors) if errors else "tasks: ok")
        return 1 if errors else 0
    tasks, errors = load(args.dir)
    if errors:
        print("\n".join(errors), file=sys.stderr)
    if args.cmd == "list":
        for t in sorted(tasks, key=lambda t: t.id):
            if args.status in (None, t.status):
                f = t.fields
                print(f"{t.id}  {t.status:<7} {f.get('priority')}  {f.get('size'):<2}  {f.get('title')}")
    else:
        best = next_task(tasks)
        print(f"{best.id}  {best.fields.get('priority')}  {best.fields.get('title')}\n{best.path}"
              if best else "no ready task")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
