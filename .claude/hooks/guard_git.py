"""Git rules of guard.sh: reads a shell command and names the first git rule it breaks.

Usage: python3 -I guard_git.py CWD COMMAND -> prints "ok", "force", "worktree" or "irreversible".

  force     git push with --force, --force-with-lease, -f in a bundle (-uf) or a +refspec,
            in any checkout (agents and the coordinator never force-push).
  worktree  git push, merge or rebase whose directory is an agent worktree: the session
            directory, a `cd` earlier in the same command, or `git -C <dir>`.
  irreversible  a git command that throws away uncommitted work, in any checkout: reset --hard,
            clean -f, checkout -- or . or -f, restore without --staged, stash drop or clear.
            The block message says: commit or `git stash push` instead. `reset --merge`,
            `clean -n`, `checkout -b`, `restore --staged`, `stash push|pop` stay allowed.

The command is cut into simple commands at newlines, ; & | ( ) and backticks; quoted text
stays one word, so `echo "git push -f"` is not a push. Wrappers are skipped: VAR=value, env,
sudo, command, exec, nohup, time, xargs, and `sh -c "<command>"` is checked as a command.
A seatbelt, not a security boundary. Tests: guard.test.sh.
"""

import os
import re
import shlex
import subprocess
import sys

WRAPPERS = {"env", "sudo", "command", "exec", "nohup", "time", "builtin", "eval", "xargs", "nice"}
WRAPPER_OPTS_WITH_VALUE = {"-u", "-g", "-C", "-S", "-P", "-n"}
SHELLS = {"sh", "bash", "zsh", "dash"}
GIT_OPTS_WITH_VALUE = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env", "--exec-path"}
SEPARATOR_CHARS = set(";&|()`\n")
WORKTREE_PATH = re.compile(r"/\.(t3|claude)/worktrees/")


def words(cmd):
    """Shell words with separators as their own items; a plain split if the quotes do not balance."""
    cmd = cmd.replace("\\\n", " ")
    lex = shlex.shlex(cmd, posix=True, punctuation_chars="".join(sorted(SEPARATOR_CHARS)))
    lex.whitespace = " \t\r"
    lex.whitespace_split = True
    try:
        return list(lex)
    except ValueError:
        return re.findall(r"[;&|()`\n]+|[^\s;&|()`]+", cmd)


def simple_commands(cmd):
    cur = []
    for w in words(cmd):
        if set(w) <= SEPARATOR_CHARS:
            if cur:
                yield cur
            cur = []
        else:
            cur.append(w)
    if cur:
        yield cur


def resolve(base, path):
    path = os.path.expanduser(path)
    return os.path.normpath(path if os.path.isabs(path) else os.path.join(base, path))


def linked_worktree(d):
    """True for an agent worktree: by its path (.t3/ or .claude/worktrees) or by git itself."""
    if WORKTREE_PATH.search(d + "/"):
        return True
    if not os.path.isdir(d):
        return False
    try:
        out = subprocess.run(
            ["git", "-C", d, "rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"],
            capture_output=True, text=True, timeout=5, check=False,
        ).stdout.split("\n")
    except (OSError, subprocess.SubprocessError):
        return False
    return len(out) >= 2 and out[0] != "" and out[0] != out[1]


def short_flag(args, letter):
    """True when a short option bundle (`-fd`, `-xdf`) holds LETTER; `--long` options do not count."""
    return any(a.startswith("-") and not a.startswith("--") and letter in a[1:] for a in args)


def discards_work(sub, args):
    """True for a git subcommand that throws away uncommitted work (see "irreversible" above)."""
    if sub == "reset":
        return "--hard" in args
    if sub == "clean":
        dry = "--dry-run" in args or short_flag(args, "n")
        return not dry and ("--force" in args or short_flag(args, "f"))
    if sub == "checkout":
        return "--" in args or "." in args or "--force" in args or short_flag(args, "f")
    if sub == "restore":
        staged = "--staged" in args or short_flag(args, "S")
        worktree = "--worktree" in args or short_flag(args, "W")
        return worktree or not staged
    if sub == "stash":
        return bool(args) and args[0] in ("drop", "clear")
    return False


def skip_wrappers(w):
    """Index of the program word, or a nested command string for `sh -c`."""
    i = 0
    while i < len(w):
        t = w[i]
        if re.fullmatch(r"[A-Za-z_]\w*=.*", t):
            i += 1
        elif t in WRAPPERS:
            i += 1
            while i < len(w) and w[i].startswith("-"):
                i += 2 if w[i] in WRAPPER_OPTS_WITH_VALUE else 1
        elif os.path.basename(t) in SHELLS:
            j = i + 1
            while j < len(w) and w[j].startswith("-"):
                if "c" in w[j][1:] and not w[j].startswith("--") and j + 1 < len(w):
                    return None, w[j + 1]
                j += 1
            return None, None
        else:
            return i, None
    return None, None


def check(cwd, cmd, session_linked, depth=0):
    cur = cwd
    for w in simple_commands(cmd):
        if w[0] in ("cd", "pushd"):
            if len(w) == 1:
                cur = os.path.expanduser("~")
            elif w[1] != "-":
                cur = resolve(cur, w[1])
            continue
        i, nested = skip_wrappers(w)
        if nested is not None and depth < 3:
            found = check(cur, nested, session_linked, depth + 1)
            if found != "ok":
                return found
            continue
        if i is None or os.path.basename(w[i]) != "git":
            continue
        i += 1
        target = cur
        while i < len(w) and w[i].startswith("-"):
            if w[i] == "-C" and i + 1 < len(w):
                target = resolve(target, w[i + 1])
            i += 2 if w[i] in GIT_OPTS_WITH_VALUE else 1
        if i >= len(w):
            continue
        sub, args = w[i], w[i + 1:]
        if sub == "push":
            for a in args:
                if a.startswith(("--force", "--force-with-lease")) or a == "--force-if-includes":
                    return "force"
                if a.startswith("+") or (a.startswith("-") and not a.startswith("--") and "f" in a):
                    return "force"
        if sub in ("push", "merge", "rebase") and (session_linked or linked_worktree(target)):
            return "worktree"
        if discards_work(sub, args):
            return "irreversible"
    return "ok"


def main():
    cwd, cmd = sys.argv[1], sys.argv[2]
    cwd = cwd or os.getcwd()
    print(check(cwd, cmd, linked_worktree(cwd)))


if __name__ == "__main__":
    main()
