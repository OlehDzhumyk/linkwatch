#!/bin/sh
# Installs the git pre-commit hook: `ak privacy --staged` (task 0257) on the staged lines.
# Run once per clone (worktrees share it).
set -eu
hooks="$(git rev-parse --git-common-dir)/hooks"
cat > "$hooks/pre-commit" <<'H'
#!/bin/sh
# Private patterns in .git/info/privacy-patterns. Without ak the commit stops: install agent-kit.
command -v ak >/dev/null 2>&1 || { echo "pre-commit: ak not found; install agent-kit (tasks/README.md)"; exit 1; }
exec ak privacy --staged
H
chmod +x "$hooks/pre-commit"
echo "installed: $hooks/pre-commit"
