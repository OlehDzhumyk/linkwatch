"""Command rules of guard.sh (git, secret, depth): names the first rule a shell command breaks.

Usage: python3 -I guard_git.py CWD COMMAND -> prints "ok", "force", "worktree", "remote", "irreversible", "secret" or "depth".

  force     git push with --force, --force-with-lease, -f in a bundle (-uf) or a +refspec,
            in any checkout (agents and the coordinator never force-push).
  worktree  git push, merge or rebase whose directory is an agent worktree: the session
            directory, a `cd` earlier in the same command, or `git -C <dir>`.
  remote    git push that deletes or rewrites remote refs: --mirror, --delete, -d, --prune, a
            `:ref` refspec. Any checkout. `--dry-run` stays allowed.
  irreversible  a git command that throws away uncommitted work, in any checkout: reset --hard,
            clean -f, checkout -- or . or -f or `<rev> <path>`, switch -f or --discard-changes,
            rm -f (not with --cached), restore without --staged, stash drop or clear.
            The block message says: commit or `git stash push` instead. `reset --merge`,
            `clean -n`, `checkout -b`, `restore --staged`, `stash push|pop` stay allowed.
  secret    a command word names a dotenv file: `.env`, `dir/.env.local`, `X=.env`, `@.env`,
            `HEAD:.env`, `.env*`, `.env.local.bak`, or the name in quoted code (`open('.env')`);
            not `process.env`, not `.env.example`. Words come from the same parser as the git
            rules, so heredoc bodies are not paths and `sh -c` text is read. Quoted prose is one
            word: `.env` after a space passes, `'.env'` inside it blocks.
  depth     commands nest deeper than MAX_DEPTH (eval, sh -c, `$(...)`): not checked, so blocked.

The command is cut into simple commands at newlines, ; & | ( ) and backticks; quoted text
stays one word, so `echo "git push -f"` is not a push. Heredoc bodies are text, not commands
(unless a shell reads them, also behind a wrapper such as `| sudo sh`, or an unquoted body
holds `$(...)`). Wrappers are skipped: VAR=value,
env (also `env -S`), sudo, command, exec, nohup, time, timeout, nice, xargs (its input words
count as arguments), `eval`, `find -exec`, and `sh -c "<command>"` is checked as a command.
Variables set in the same command line are expanded (`g=git; $g push -f`). A program name
built at run time (`$(which git)`, an unknown `$VAR`) is read as git: its arguments are checked
by the git rules. `git -c alias.x=... x` is resolved.
A seatbelt, not a security boundary. Tests: guard.test.sh.
"""

import os
import re
import shlex
import subprocess
import sys

SUBST = "\x00"  # stands for a command substitution whose output is not known
WRAPPERS = {"env", "sudo", "command", "exec", "nohup", "time", "builtin", "xargs", "nice",
            "timeout", "setsid", "ionice", "stdbuf"}
WRAPPER_OPTS_WITH_VALUE = {
    "env": {"-u", "-C"},
    "sudo": {"-u", "-g", "-C", "-p", "-h", "-U", "-D", "-R", "-T"},
    "nice": {"-n"},
    "timeout": {"-s", "-k", "--signal", "--kill-after"},
    "ionice": {"-c", "-n", "-p"},
    "stdbuf": {"-i", "-o", "-e"},
    "xargs": {"-I", "-L", "-n", "-P", "-s", "-E", "-d", "-a"},
    "exec": {"-a"},
}
SHELLS = {"sh", "bash", "zsh", "dash"}
EXPORTERS = {"export", "declare", "local", "readonly", "typeset"}
FIND_EXEC = {"-exec", "-execdir", "-ok", "-okdir"}
GIT_OPTS_WITH_VALUE = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env", "--exec-path"}
CHECKOUT_OPTS_WITH_VALUE = {"-b", "-B", "--orphan", "--conflict", "--pathspec-from-file", "--unified"}
SEPARATOR_CHARS = set(";&|()`\n")
WORKTREE_PATH = re.compile(r"/\.(t3|claude)/worktrees/")
ASSIGNMENT = re.compile(r"[A-Za-z_]\w*=.*", re.S)
VARIABLE = re.compile(r"\$(\w+|\{\w+\})")
HEREDOC = re.compile(
    r"(?<!<)<<(?!<)-?[ \t]*(['\"]?)(\w+)\1([^\n]*)\n(.*?)^[ \t]*\2[ \t]*$", re.S | re.M)
SHELL_READS_HEREDOC = re.compile(r"(?:^|[\s;&|(])(?:sh|bash|zsh|dash)(?:\s+-\S+)*\s*$")
# A dotenv file named in a word: as a path (`dir/.env.local.bak`, `@.env`, `HEAD:.env`, `.env*`)
# or inside quoted code (`open('.env')`). A `.example` part makes it a template.
DOTENV = re.compile(
    r"""(?:^|[/=<>'"(@:])\.env(?:\.(?!example(?![\w-]))[\w-]+)*(?=$|['"),;*]|\.\*)""")
MAX_DEPTH = 4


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


def strip_heredocs(cmd):
    """Drop heredoc bodies: they are text. Keep a body that a shell reads, and `$(...)` of an
    unquoted body (the shell runs those). The rest of the `<<EOF` line stays: `<<EOF && cmd`."""
    def repl(m):
        line_start = m.string.rfind("\n", 0, m.start()) + 1
        if (SHELL_READS_HEREDOC.search(m.string[line_start:m.start()])
                or feeds_a_shell(m.group(3))):
            return m.group(0)
        runs = [] if m.group(1) else re.findall(r"\$\([^\n]*?\)|`[^`\n]*`", m.group(4))
        return "\n".join([m.group(3)] + runs)
    return HEREDOC.sub(repl, cmd)


def feeds_a_shell(rest):
    """True when a command on REST, the rest of the `<<EOF` line, is a shell that reads its input
    (`<<EOF bash`, `<<EOF | sudo sh`): only options after the shell, no script to run."""
    for w in simple_commands(rest):
        i = skip_wrappers(w)[0]
        if i is not None and os.path.basename(w[i]) in SHELLS and all(a.startswith("-") for a in w[i + 1:]):
            return True
    return False


def quoted_substitutions(cmd):
    """Inner text of `$(...)` and backticks inside double quotes: the shell runs them."""
    found, i, quote = [], 0, None
    while i < len(cmd):
        c = cmd[i]
        if c == "\\" and quote != "'":
            i += 1
        elif quote is None and c in "'\"":
            quote = c
        elif c == quote:
            quote = None
        elif quote == '"' and cmd.startswith("$(", i):
            depth, j = 1, i + 2
            while j < len(cmd) and depth:
                depth += {"(": 1, ")": -1}.get(cmd[j], 0)
                j += 1
            found.append(cmd[i + 2:j - 1])
            i = j - 1
        elif quote == '"' and c == "`":
            end = cmd.find("`", i + 1)
            if end < 0:
                break
            found.append(cmd[i + 1:end])
            i = end
        i += 1
    return found


def static_output(inner):
    """The words an `echo` or `printf` substitution prints, or None when not known."""
    if len(inner) < 2 or inner[0] not in ("echo", "printf") or any(SUBST in t or "%" in t for t in inner):
        return None
    return [t for t in inner[1:] if not (inner[0] == "echo" and t.startswith("-"))]


def simple_commands(cmd):
    """Simple commands in running order, as word lists. A substitution `$(...)` or backtick pair
    gives its inner commands first; the outer word keeps SUBST, or the printed words of echo."""
    out, cur, stack = [], [], []

    def flush():
        nonlocal cur
        if cur:
            out.append(cur)
        cur = []

    def close():
        nonlocal cur
        outer = stack.pop()[1]
        printed = static_output(cur)
        flush()
        cur = outer
        if printed is not None and cur and cur[-1] == SUBST:
            cur[-1:] = printed
        elif printed is not None and len(printed) == 1 and cur and cur[-1].endswith(SUBST):
            cur[-1] = cur[-1][:-1] + printed[0]

    def separator(ch, after_word):
        nonlocal cur
        top = stack[-1][0] if stack else None
        if ch == "(" and after_word and cur[-1].endswith("$"):
            cur[-1] = cur[-1][:-1] + SUBST
            stack.append(("(", cur))
            cur = []
        elif ch == "`" and top != "`":
            if cur and cur[-1].endswith("="):
                cur[-1] += SUBST
            else:
                cur.append(SUBST)
            stack.append(("`", cur))
            cur = []
        elif (ch == ")" and top == "(") or (ch == "`" and top == "`"):
            close()
        elif ch == "(":
            flush()
            stack.append(("g", []))
        elif ch == ")" and top == "g":
            flush()
            stack.pop()
        else:
            flush()

    for tok in words(cmd):
        if set(tok) <= SEPARATOR_CHARS:
            for k, ch in enumerate(tok):
                separator(ch, k == 0 and bool(cur))
        elif cur and cur[-1].endswith(SUBST) and tok.startswith("/"):
            cur[-1] += tok  # `$(pwd)/scripts/x`: one word
        else:
            cur.append(tok)
    flush()
    return out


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


def positionals(args, opts_with_value):
    out, skip = [], False
    for a in args:
        if skip:
            skip = False
        elif a in opts_with_value:
            skip = True
        elif not a.startswith("-"):
            out.append(a)
    return out


def discards_work(sub, args):
    """True for a git subcommand that throws away uncommitted work (see "irreversible" above)."""
    if sub == "reset":
        return "--hard" in args
    if sub == "clean":
        dry = "--dry-run" in args or short_flag(args, "n")
        return not dry and ("--force" in args or short_flag(args, "f"))
    if sub == "checkout":
        return ("--" in args or "." in args or "--force" in args or short_flag(args, "f")
                or len(positionals(args, CHECKOUT_OPTS_WITH_VALUE)) >= 2)  # `<rev> <path>`
    if sub == "switch":
        return "--force" in args or "--discard-changes" in args or short_flag(args, "f")
    if sub == "rm":
        return ("--force" in args or short_flag(args, "f")) and "--cached" not in args
    if sub == "restore":
        staged = "--staged" in args or short_flag(args, "S")
        worktree = "--worktree" in args or short_flag(args, "W")
        return worktree or not staged
    if sub == "stash":
        return bool(args) and args[0] in ("drop", "clear")
    return False


def deletes_remote_refs(args):
    """True for a push that removes or overwrites refs of the remote (see "remote" above)."""
    if "--dry-run" in args or short_flag(args, "n"):
        return False
    if any(a in ("--mirror", "--delete", "--prune") for a in args) or short_flag(args, "d"):
        return True
    return any(a.startswith(":") and len(a) > 1 for a in args)


def push_rule(args):
    for a in args:
        if a.startswith(("--force", "--force-with-lease")) or a == "--force-if-includes":
            return "force"
        if a.startswith("+") or short_flag([a], "f"):
            return "force"
    return "remote" if deletes_remote_refs(args) else "ok"


def skip_wrappers(w):
    """(index of the program word, nested command string, True when xargs fed it).
    A nested string comes from `sh -c`, `eval` and `env -S`."""
    i, via_xargs = 0, False
    while i < len(w):
        t = w[i]
        if ASSIGNMENT.fullmatch(t):
            i += 1
        elif t == "eval":
            return None, " ".join(w[i + 1:]), False
        elif t in WRAPPERS:
            i += 1
            via_xargs = via_xargs or t == "xargs"
            opts = WRAPPER_OPTS_WITH_VALUE.get(t, set())
            while i < len(w) and w[i].startswith("-"):
                if t == "env" and (w[i] in ("-S", "--split-string") or w[i].startswith("-S")):
                    value = w[i + 1] if len(w[i]) == 2 or w[i] == "--split-string" else w[i][2:]
                    rest = w[i + 2:] if len(w[i]) == 2 or w[i] == "--split-string" else w[i + 1:]
                    return None, " ".join([value, shlex.join(rest)]), False
                if w[i] == "--":
                    i += 1
                    break
                i += 2 if w[i] in opts else 1
            if t == "timeout" and i < len(w):
                i += 1  # the duration
        elif os.path.basename(t) in SHELLS:
            j = i + 1
            while j < len(w) and w[j].startswith("-"):
                if "c" in w[j][1:] and not w[j].startswith("--") and j + 1 < len(w):
                    return None, w[j + 1], False
                j += 1
            return i, None, False  # a shell with no `-c`: the program is the shell itself
        else:
            return i, None, via_xargs
    return None, None, False


def program_is_git(p):
    """git itself, or a name built at run time (`$g`, `$(which git)`): read as git."""
    base = os.path.basename(p)
    return base == "git" or SUBST in base or base.startswith("$")


def expand(w, env):
    """Replace `$name` and `${name}` that a command earlier in the line set. An unknown name stays."""
    out = []
    for t in w:
        m = VARIABLE.fullmatch(t)
        key = m.group(1).strip("{}") if m else None
        if m and key in env:
            out.extend(env[key].split())
        else:
            out.append(VARIABLE.sub(
                lambda mm: env.get(mm.group(1).strip("{}"), mm.group(0)), t))
    return out


class Walk:
    """State while one command line is read: directory, variables, the command before."""

    def __init__(self, cwd, session_linked):
        self.cwd, self.linked, self.env, self.prev = cwd, session_linked, {}, []

    def record(self, assignments):
        for a in assignments:
            if ASSIGNMENT.fullmatch(a):
                k, _, v = a.partition("=")
                self.env[k] = v


def check(cwd, cmd, session_linked, depth=0):
    cmd = strip_heredocs(cmd)
    for inner in quoted_substitutions(cmd):
        if depth >= MAX_DEPTH:
            return "depth"
        found = check(cwd, inner, session_linked, depth + 1)
        if found != "ok":
            return found
    walk = Walk(cwd, session_linked)
    for w in simple_commands(cmd):
        found = check_simple(walk, w, depth)
        walk.prev = w
        if found != "ok":
            return found
    return "ok"


def check_simple(walk, w, depth):
    if any(DOTENV.search(t) for t in w):
        return "secret"
    if all(ASSIGNMENT.fullmatch(t) for t in w):
        walk.record(w)
        return "ok"
    if w[0] in EXPORTERS:
        walk.record(w[1:])
        return "ok"
    w = expand(w, walk.env)
    if w[0] in ("cd", "pushd"):
        if len(w) == 1:
            walk.cwd = os.path.expanduser("~")
        elif w[1] != "-":
            walk.cwd = resolve(walk.cwd, w[1])
        return "ok"
    i, nested, via_xargs = skip_wrappers(w)
    if nested is not None:
        return check(walk.cwd, nested, walk.linked, depth + 1) if depth < MAX_DEPTH else "depth"
    if i is None:
        return "ok"
    if os.path.basename(w[i]) == "find":
        return check_find(walk, w[i + 1:], depth)
    if not program_is_git(w[i]):
        return "ok"
    extra = [x for t in walk.prev[1:] for x in shlex.split(t)] if via_xargs and walk.prev else []
    return check_git(walk, w[i + 1:] + extra, depth)


def check_find(walk, args, depth):
    """`find ... -exec CMD {} \\;` runs CMD: check it as a simple command."""
    for j, a in enumerate(args):
        if a in FIND_EXEC:
            if depth >= MAX_DEPTH:
                return "depth"
            inner = []
            for t in args[j + 1:]:
                if t in FIND_EXEC or t == "+":
                    break
                inner.append(t)
            if inner:
                found = check_simple(walk, inner, depth + 1)
                if found != "ok":
                    return found
    return "ok"


def check_git(walk, w, depth):
    """W: the words after `git`. Git options (-C, -c) come first, then the subcommand."""
    i, target, aliases = 0, walk.cwd, {}
    while i < len(w) and w[i].startswith("-"):
        if w[i] == "-C" and i + 1 < len(w):
            target = resolve(target, w[i + 1])
        if w[i] == "-c" and i + 1 < len(w) and w[i + 1].startswith("alias."):
            name, _, value = w[i + 1][len("alias."):].partition("=")
            aliases[name] = value
        i += 2 if w[i] in GIT_OPTS_WITH_VALUE else 1
    if i >= len(w):
        return "ok"
    sub, args = w[i], w[i + 1:]
    if sub in aliases:
        value = aliases[sub]
        if value.startswith("!"):
            text = " ".join([value[1:], shlex.join(args)])
            return check(walk.cwd, text, walk.linked, depth + 1) if depth < MAX_DEPTH else "depth"
        parts = shlex.split(value) or [sub]
        sub, args = parts[0], parts[1:] + args
    rule = push_rule(args) if sub == "push" else "ok"
    if rule == "force":
        return rule
    if sub in ("push", "merge", "rebase") and (walk.linked or linked_worktree(target)):
        return "worktree"
    if rule != "ok":
        return rule
    return "irreversible" if discards_work(sub, args) else "ok"


def main():
    cwd, cmd = sys.argv[1], sys.argv[2]
    cwd = cwd or os.getcwd()
    print(check(cwd, cmd, linked_worktree(cwd)))


if __name__ == "__main__":
    main()
