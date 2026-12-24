#!/usr/bin/env python3
"""PostToolUse hook (Read|Bash): tells a coordinator when its context fills. It only warns.

A coordinator = a main session (not a subagent) that started 3 or more agents; other sessions get nothing.
A T3 worker that itself started 3 agents also counts: the hook cannot tell it from a coordinator.
1. A tool result over COORD_READ_BYTES (10000): "send long reads to a subagent". At most once in COORD_REPEAT_SEC (300).
   HANDOFF.md, AGENTS.md, CLAUDE.md and files in tasks/, reviews/, .briefs/ are its own work: no warning.
2. A context over COORD_CONTEXT_TOKENS (200000): "finish the wave". Again only 50000 tokens later.
Any error: no output, exit 0. The hook must never stop work.
"""
import fcntl, json, os, re, sys, tempfile, time

OWN = re.compile(r"(^|[/\s])((HANDOFF|AGENTS|CLAUDE)\.md(?=\s|$)|(tasks|reviews|\.briefs)/)")
PLAIN_READ = re.compile(r"\s*(cd \S+ && )?(cat|head|tail|sed -n)\b[^|;&>]*")
START = dict(offset=0, agents=0, tokens=0, warned=0, read_warned=0)


def size(value):  # text only: base64 of a picture is not text
    if isinstance(value, str):
        return len(value.encode())
    if isinstance(value, list):
        return sum(size(v) for v in value)
    if isinstance(value, dict):
        if value.get("type") == "image" or value.get("isImage") or value.get("persistedOutputPath"):
            return 0  # a persisted output: the model sees only a short preview
        if "stdout" in value:  # Bash also returns fields that the model does not see
            return size(value["stdout"]) + size(value.get("stderr"))
        return sum(size(v) for k, v in value.items() if k != "base64")
    return 0


def update(state, path):
    """Read only the new complete lines of the transcript."""
    if os.path.getsize(path) < state["offset"]:
        state.update(offset=0, agents=0, tokens=0)
    with open(path, "rb") as f:
        f.seek(state["offset"])
        for line in f:
            if not line.endswith(b"\n"):
                break
            state["offset"] += len(line)
            if b'"usage"' not in line and b'"tool_use"' not in line:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            message = row.get("message")
            if row.get("type") != "assistant" or row.get("isSidechain") or not isinstance(message, dict):
                continue
            u = message.get("usage") or {}
            total = sum(u.get(k) or 0 for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
            state["tokens"] = total or state["tokens"]
            for b in message.get("content") or []:
                if isinstance(b, dict) and b.get("type") == "tool_use":
                    state["agents"] += b["name"] == "Agent" or b["name"].endswith("delegate_task")


def own(tool_input):
    command = tool_input.get("command")
    if command:
        return bool(PLAIN_READ.fullmatch(command) and OWN.search(command))
    return bool(OWN.search(tool_input.get("file_path") or ""))


def main():
    read_bytes, context, repeat = (int(os.environ.get(k, d)) for k, d in
                                   (("COORD_READ_BYTES", 10000), ("COORD_CONTEXT_TOKENS", 200000), ("COORD_REPEAT_SEC", 300)))
    call = json.load(sys.stdin)
    if call.get("agent_id"):
        return
    folder = os.path.join(tempfile.gettempdir(), f"coordinator-context-{os.getuid()}")
    os.makedirs(folder, mode=0o700, exist_ok=True)
    store = os.path.join(folder, re.sub(r"[^\w-]", "_", call["session_id"]) + ".json")
    notes = []
    with open(store, "a+") as f:
        fcntl.flock(f, fcntl.LOCK_EX)  # parallel tool calls run this hook at the same time
        f.seek(0)
        try:
            state = {**START, **json.load(f)}
        except (ValueError, TypeError):
            state = dict(START)
        update(state, call["transcript_path"])
        if state["agents"] >= 3:
            n = size(call.get("tool_response"))
            if n > read_bytes and not own(call.get("tool_input") or {}) and time.time() - state["read_warned"] >= repeat:
                state["read_warned"] = time.time()
                notes.append(f"This result has {n // 1000} kB; a coordinator reads reports, not code or logs. Next time: "
                             "`git diff --stat`, `| tail -20`, or a subagent that reads and returns a short conclusion.")
            if state["tokens"] < context:
                state["warned"] = 0
            elif state["tokens"] >= state["warned"] + 50000:
                state["warned"] = state["tokens"]
                notes.append(f"The context is {state['tokens'] // 1000}k tokens. Finish this wave, start no new one, "
                             "update HANDOFF.md, then tell the owner that a new thread can continue.")
        f.seek(0)
        f.truncate()
        json.dump(state, f)
    if notes:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": " ".join(notes)}}))


try:
    main()
except Exception:
    pass
