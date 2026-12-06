//! The 1.0 promise for the command line (docs/RELEASE-1.0.md C4): subcommands, flags and their
//! values change only by adding. `testdata/compat/cli.txt` lists them; a script or a systemd unit
//! that uses a listed one must keep working.

use super::Cli;
use clap::CommandFactory;
use std::collections::BTreeSet;

const SNAPSHOT: &str = include_str!("../testdata/compat/cli.txt");

/// One fact per line, so that a compatible addition only adds lines and a break removes one:
/// `analyze --json`, `analyze --json args=0`, `calibrate --seconds default=60`, `--config global`,
/// `compare <1> args=2..`. A positional argument is named by its place, not by its Rust field.
fn entries(cmd: &clap::Command, prefix: &str, out: &mut BTreeSet<String>) {
    for arg in cmd.get_arguments() {
        if arg.get_id() == "help" || (arg.is_global_set() && !prefix.is_empty()) {
            continue;
        }
        let name = match (arg.get_long(), arg.get_short(), arg.get_index()) {
            (Some(l), _, _) => format!("--{l}"),
            (None, Some(s), _) => format!("-{s}"),
            (None, None, i) => format!("<{}>", i.unwrap_or(0)),
        };
        let line = format!("{prefix}{name}");
        arg_facts(arg, &line, out);
        let spellings =
            arg.get_short().filter(|_| arg.get_long().is_some()).into_iter().chain(arg.get_all_short_aliases().unwrap_or_default());
        out.extend(spellings.map(|s| format!("{prefix}-{s}")));
        out.extend(arg.get_all_aliases().unwrap_or_default().into_iter().map(|a| format!("{prefix}--{a}")));
        out.insert(line);
    }
    for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
        let path = format!("{prefix}{}", sub.get_name());
        out.extend(sub.get_all_aliases().map(|a| format!("{prefix}{a}")));
        entries(sub, &format!("{path} "), out);
        out.insert(path);
    }
}

/// The facts a script relies on: how many values, the default, the values, global, env, required.
fn arg_facts(arg: &clap::Arg, line: &str, out: &mut BTreeSet<String>) {
    let takes = arg.get_action().takes_values();
    if let Some(n) = arg.get_num_args() {
        out.insert(format!("{line} args={}", if takes { n.to_string() } else { "0".into() }));
    }
    // A switch (`--json`) takes no value; clap still lists true and false and a default for it.
    if takes {
        out.extend(arg.get_possible_values().iter().map(|v| format!("{line}={}", v.get_name())));
        out.extend(arg.get_default_values().iter().map(|d| format!("{line} default={}", d.to_string_lossy())));
    }
    if arg.is_global_set() {
        out.insert(format!("{line} global"));
    }
    if let Some(env) = arg.get_env() {
        out.insert(format!("{line} env={}", env.to_string_lossy()));
    }
    if arg.is_required_set() {
        out.insert(format!("{line} required"));
    }
}

fn now() -> BTreeSet<String> {
    let mut cmd = Cli::command();
    cmd.build();
    let mut out = BTreeSet::new();
    entries(&cmd, "", &mut out);
    out
}

#[test]
fn cli_changes_only_by_adding() {
    let now = now();
    let then: BTreeSet<String> =
        SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let gone: Vec<_> = then.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "subcommands, flags, values or defaults left the 1.0 list; scripts that use them break. \
         Keep them: a rename or removal breaks the 1.0 promise and needs an owner decision: {gone:#?}"
    );
    let new: Vec<_> = now.difference(&then).collect();
    // A new required argument breaks every script that does not pass it.
    let required: Vec<_> = new.iter().filter(|l| l.ends_with(" required")).collect();
    assert!(required.is_empty(), "a new required argument breaks existing scripts; make it optional: {required:#?}");
    assert!(new.is_empty(), "new subcommands, flags or values: add these lines to testdata/compat/cli.txt: {new:#?}");
}
