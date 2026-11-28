#!/bin/sh
# Installs the git pre-commit hook: tools/privacy-check.sh on the staged files.
# Run once per clone (worktrees share it).
set -eu
hooks="$(git rev-parse --git-common-dir)/hooks"
cat > "$hooks/pre-commit" <<'H'
#!/bin/sh
exec sh "$(git rev-parse --show-toplevel)/tools/privacy-check.sh" --staged
H
chmod +x "$hooks/pre-commit"
echo "installed: $hooks/pre-commit"
