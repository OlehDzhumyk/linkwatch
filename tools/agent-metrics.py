#!/usr/bin/env python3
"""Token, context and time metrics per agent session, from local Claude Code transcripts.

Reads ~/.claude/projects/**/*.jsonl (main sessions <id>.jsonl and their subagents
<id>/subagents/*.jsonl). Nothing leaves the machine. Prompt text is never printed.

  agent-metrics.py                         # last 7 days, summary by project
  agent-metrics.py --since 2026-11-01 --by branch --project linkwatch
  agent-metrics.py --by session --csv out.csv

Only requests with a timestamp on or after --since are counted (a long session that started
before --since counts only its recent part).

Columns
  sessions   main sessions (subagent transcripts counted in `subagents`)
  requests   API requests (deduplicated by requestId)
  out_k      output tokens, thousands
  fresh_k    input + cache-creation tokens, thousands (what you pay full or 1.25x price for)
  cached_m   cache-read tokens, millions (cheap per token, but counts toward plan limits)
  peak_k     largest single-request context (input + cache read + cache creation), thousands
  wall_h     sum over sessions of last-minus-first timestamp after --since, hours (includes idle time)

--by session: a main session and its subagents share one row (first 8 characters of the session id).
--by model:   a session is counted in `sessions`/`subagents` once for every model it used;
              its wall time is split between models in proportion to their requests.
"""
import argparse, collections, csv, datetime as dt, glob, json, os, re, sys

HOME = os.path.expanduser("~")


def project_of(cwd: str) -> str:
    """Map a checkout or worktree path to a project name."""
    if not cwd:
        return "?"
    m = re.search(r"/\.t3/worktrees/([^/]+)/", cwd + "/")
    if m:
        return m.group(1)
    m = re.search(r"/\.claude/worktrees/", cwd)
    if m:
        return os.path.basename(cwd[: m.start()])
    base = os.path.basename(cwd.rstrip("/"))
    return re.sub(r"-(workflow-fixes|wt.*)$", "", base)


def ts(s):
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00")) if s else None


def parse(path, since):
    """Return requests after `since` as {request_id: (model, usage)} and the first/last timestamp after `since`."""
    reqs, first, last = {}, None, None
    cwd = branch = None
    for line in open(path, encoding="utf-8", errors="replace"):
        try:
            d = json.loads(line)
        except ValueError:
            continue
        cwd = cwd or d.get("cwd")
        branch = branch or d.get("gitBranch")
        t = ts(d.get("timestamp"))
        if t is None or t < since:
            continue
        first = first or t
        last = t
        if d.get("type") != "assistant":
            continue
        msg = d.get("message") or {}
        rid = d.get("requestId") or d.get("uuid")
        reqs[rid] = (msg.get("model") or "?", msg.get("usage") or {})
    return reqs, first, last, cwd, branch


def session_id(path):
    """Session id for a main transcript (<id>.jsonl) and for its subagents (<id>/subagents/x.jsonl)."""
    if "/subagents/" in path:
        return os.path.basename(os.path.dirname(os.path.dirname(path)))
    return os.path.basename(path)[: -len(".jsonl")]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", help="YYYY-MM-DD (default: 7 days ago)")
    ap.add_argument("--by", choices=["project", "branch", "session", "model"], default="project")
    ap.add_argument("--project", help="only this project name")
    ap.add_argument("--csv", help="also write rows to this CSV file")
    a = ap.parse_args()
    since = ts(a.since + "T00:00:00+00:00") if a.since else dt.datetime.now(dt.timezone.utc) - dt.timedelta(days=7)

    rows = collections.defaultdict(collections.Counter)
    for path in glob.glob(f"{HOME}/.claude/projects/**/*.jsonl", recursive=True):
        if os.path.getmtime(path) < since.timestamp():
            continue
        reqs, first, last, cwd, branch = parse(path, since)
        if not reqs:
            continue
        sub = "/subagents/" in path
        proj = project_of(cwd)
        if a.project and proj != a.project:
            continue
        fixed = {"project": proj, "branch": f"{proj} {branch or '?'}",
                 "session": f"{proj} {session_id(path)[:8]}"}

        per_model = collections.Counter()
        for model, u in reqs.values():
            per_model[model] += 1
            c = rows[fixed.get(a.by, model)]
            c["requests"] += 1
            c["out"] += u.get("output_tokens", 0)
            c["fresh"] += u.get("input_tokens", 0) + u.get("cache_creation_input_tokens", 0)
            c["cached"] += u.get("cache_read_input_tokens", 0)
            ctx = u.get("input_tokens", 0) + u.get("cache_read_input_tokens", 0) + u.get("cache_creation_input_tokens", 0)
            c["peak"] = max(c["peak"], ctx)

        wall = (last - first).total_seconds() if first and last else 0.0
        shares = ({fixed[a.by]: 1.0} if a.by != "model"
                  else {m: n / len(reqs) for m, n in per_model.items()})
        for key, share in shares.items():
            c = rows[key]
            if sub:
                c["subagents"] += 1
            else:
                c["sessions"] += 1
                c["wall_s"] += wall * share

    hdr = ["key", "sessions", "subagents", "requests", "out_k", "fresh_k", "cached_m", "peak_k", "wall_h"]
    out = []
    for k, c in sorted(rows.items(), key=lambda kv: -kv[1]["cached"]):
        out.append([k, c["sessions"], c["subagents"], c["requests"], round(c["out"] / 1e3),
                    round(c["fresh"] / 1e3), round(c["cached"] / 1e6, 1), round(c["peak"] / 1e3),
                    round(c["wall_s"] / 3600, 1)])
    w = [max(len(str(r[i])) for r in out + [hdr]) for i in range(len(hdr))]
    print(f"since {since.date()}  (by {a.by})")
    for r in [hdr] + out:
        print("  ".join(str(v).ljust(w[i]) if i == 0 else str(v).rjust(w[i]) for i, v in enumerate(r)))
    if a.csv:
        with open(a.csv, "w", newline="") as f:
            csv.writer(f).writerows([hdr] + out)


if __name__ == "__main__":
    sys.exit(main())
