#!/bin/sh
# Prints the total bytes of the agent context files (AGENTS.md, CLAUDE.md). Every agent session
# reads them, so their size is a budget: tools/agent-context-budget.json. CI fails above it.
set -eu
cd "$(dirname "$0")/.."
cat AGENTS.md CLAUDE.md | wc -c | tr -d ' '
