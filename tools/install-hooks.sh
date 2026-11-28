#!/bin/sh
# Installs the git pre-commit hook: tools/privacy-check.sh on the staged files.
# Run once per clone (worktrees share it).
set -eu
hooks="$(git rev-parse --git-common-dir)/hooks"
cat > "$hooks/pre-commit" <<'H'
#!/bin/sh
# Branches made before the check existed have no script: skip there, do not block the commit.
check="$(git rev-parse --show-toplevel)/tools/privacy-check.sh"
[ -f "$check" ] || exit 0
exec sh "$check" --staged
H
chmod +x "$hooks/pre-commit"
echo "installed: $hooks/pre-commit"
