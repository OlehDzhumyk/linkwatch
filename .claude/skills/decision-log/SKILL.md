---
name: decision-log
description: Keep an append-only decision log (.audit/decisions.tsv) during an unattended run, then audit it against the session transcript. Use when the brief or the coordinator runs with no owner in the chat.
---

# /decision-log

You run with no owner in the chat. The owner reads the result later. The log tells the owner what you decided, why, and what proves it, without the full transcript.

## Log a row
Run `scripts/log-decision.sh <task> <decision> <options> <reason> <evidence>`. It prints the row id.
- Columns: `id`, `time`, `task`, `decision`, `options`, `reason`, `evidence`, `supersedes`. File: `.audit/decisions.tsv` (gitignored; `DECISION_LOG` changes it).
- `options`: the choices that you compared, separated by `|`. `reason`: one plain sentence. `evidence`: a pointer, not prose: commit sha, `path:line`, test name, artifact path, review file.
- Log a fork, a default that you took for the owner, a revert, a skipped check, a retry and its cause, a stop. Do not log routine steps.
- Use the script, not `echo`. It keeps each cell on one line and makes cells that start with `=`, `+`, `-` or `@` safe for a spreadsheet.

## Correct a row
Never edit or delete a row. A wrong row gets a new row: `scripts/log-decision.sh --supersedes <id> <task> <new decision> ...`. The reason says what was wrong.

## Audit (at the end of the run, before the report)
1. Find this session transcript: `~/.claude/projects/<dashed path>/<session id>.jsonl`. The dashed path is the absolute project path with each `/` and `.` changed to `-`. Read only this session file, not other sessions.
2. For each row, find the evidence:
   - a commit sha: `git cat-file -e <sha>` passes;
   - a `path:line` or an artifact: the file exists and shows the claim;
   - a check result: the command and its output are in the transcript (`grep -F` on the JSONL).
3. A row with no evidence: append `--supersedes <id>` with decision `audit: no evidence for row <id>` and the reason.
4. A decision that is in the transcript but not in the log (a fork, a revert, a skipped check): append it now.
5. In the report and in `HANDOFF.md` "Needs owner", give the count: `DECISIONS: <n> rows, <n> without evidence (ids), <n> added by the audit`.

## Rules
- The log is a record, not a permission. A decision that needs the owner still goes to "Needs owner".
- Keep personal data and secrets out of the cells.
