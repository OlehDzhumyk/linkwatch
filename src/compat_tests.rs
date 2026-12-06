//! The 1.0 promise for the command line (docs/RELEASE-1.0.md C4): subcommands, flags and their
//! values change only by adding. `testdata/compat/cli.txt` lists them; a script or a systemd unit
//! that uses a listed one must keep working.

use super::Cli;
use clap::CommandFactory;
use std::collections::BTreeSet;

const SNAPSHOT: &str = include_str!("../testdata/compat/cli.txt");

/// One line per subcommand, flag, positional argument and enum value: `analyze --json`,
/// `compare <sessions>`, `support-report --audience=isp`. Global flags have no subcommand.
fn entries(cmd: &clap::Command, prefix: &str, out: &mut BTreeSet<String>) {
    for arg in cmd.get_arguments() {
        let id = arg.get_id().as_str();
        if matches!(id, "help" | "version") || (arg.is_global_set() && !prefix.is_empty()) {
            continue;
        }
        let name = match (arg.get_long(), arg.get_short()) {
            (Some(l), _) => format!("--{l}"),
            (None, Some(s)) => format!("-{s}"),
            (None, None) => format!("<{id}>"),
        };
        let line = format!("{prefix}{name}");
        if let Some(s) = arg.get_short().filter(|_| arg.get_long().is_some()) {
            out.insert(format!("{prefix}-{s}"));
        }
        if let Some(env) = arg.get_env() {
            out.insert(format!("env {}", env.to_string_lossy()));
        }
        // A switch (`--json`) takes no value; clap still lists true and false for it.
        let values = if arg.get_action().takes_values() { arg.get_possible_values() } else { vec![] };
        for v in values.iter().filter(|v| !v.is_hide_set()) {
            out.insert(format!("{line}={}", v.get_name()));
        }
        out.insert(line);
    }
    for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
        out.insert(sub.get_name().to_string());
        entries(sub, &format!("{prefix}{} ", sub.get_name()), out);
    }
}

#[test]
fn cli_changes_only_by_adding() {
    let mut now = BTreeSet::new();
    entries(&Cli::command(), "", &mut now);
    let then: BTreeSet<String> =
        SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let gone: Vec<_> = then.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "subcommands, flags or values left the 1.0 list; scripts that use them break. \
         Keep them: a rename or removal breaks the 1.0 promise and needs an owner decision: {gone:#?}"
    );
    let new: Vec<_> = now.difference(&then).collect();
    assert!(new.is_empty(), "new subcommands, flags or values: add these lines to testdata/compat/cli.txt: {new:#?}");
}
