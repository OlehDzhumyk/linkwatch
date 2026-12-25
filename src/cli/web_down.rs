//! The texts of the `web` commands when the service does not answer on its port (tasks 0830, 0846).
//!
//! Nothing listens there, or another program does. A command cannot see why nothing listens, so that
//! text names the usual causes as possible, each with its step, and points to the journal for the real one.

use super::wire::port::LONGEST_PAUSE;
use std::net::SocketAddr;
use std::path::Path;

/// How a person starts and restarts the service on this system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Manager {
    Systemd,
    /// No service of this name exists there (macOS, Windows), or systemd does not run (another init,
    /// a container): the text names no command.
    NoService,
}

/// The folder exists only while systemd is the running init: the test of `sd_booted(3)`.
const SYSTEMD_RUNS: &str = "/run/systemd/system";

impl Manager {
    /// `systemd_runs`: [`SYSTEMD_RUNS`]; a test gives another folder.
    fn here(systemd_runs: &Path) -> Self {
        if cfg!(target_os = "linux") && systemd_runs.is_dir() { Self::Systemd } else { Self::NoService }
    }
}

/// Nothing listens on `addr`: the causes and the steps.
pub(crate) fn not_listening(addr: SocketAddr) -> String {
    text(addr, Manager::here(Path::new(SYSTEMD_RUNS)))
}

/// What a running service does about a port that it did not get (task 0846). A command cannot see if the
/// service stopped its tries, for example without a permission, so the text promises no server.
pub(crate) fn tries_again() -> String {
    format!(
        "the service tries the port again, at most {} s apart, unless its journal line \"web UI not available\" says that it does not \
         try again",
        LONGEST_PAUSE.as_secs()
    )
}

/// Another program answers on `addr`. A free port alone needs no restart, a change of the config does.
pub(crate) fn other_program(addr: SocketAddr) -> String {
    format!(
        "Another program answers on {addr}: port busy. Stop that program: if the service runs, {}. Or change [web] \
         listen in the config, then restart the service.",
        tries_again()
    )
}

fn text(addr: SocketAddr, manager: Manager) -> String {
    let (start, restart, journal) = match manager {
        Manager::Systemd => (
            "start it: sudo systemctl start linkwatch",
            "restart the service: sudo systemctl restart linkwatch",
            "sudo journalctl -u linkwatch | grep \"web UI not available\"",
        ),
        Manager::NoService => ("start it", "restart the service", "the line \"web UI not available\" in the log of the service"),
    };
    format!(
        "The linkwatch service does not answer on {addr}. If the service is stopped, {start}. If it runs, it possibly could not take \
         the port: another program holds it, the address is not on this computer yet, or there is another cause. See the cause: \
         {journal}. In the first two cases the service tries again, at most {} s apart: stop the other program, wait, and run the \
         command again. If that does not help, correct the cause or change [web] listen in the config, then {restart}.",
        LONGEST_PAUSE.as_secs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_the_causes_as_possible_and_a_step_that_this_system_has() {
        let addr: SocketAddr = "127.0.0.1:8080".parse().unwrap();
        for (manager, start, restart) in [
            (
                Manager::Systemd,
                "is stopped, start it: sudo systemctl start linkwatch.",
                "then restart the service: sudo systemctl restart linkwatch.",
            ),
            (Manager::NoService, "is stopped, start it.", "then restart the service."),
        ] {
            let text = text(addr, manager);
            assert!(text.contains("does not answer on 127.0.0.1:8080") && text.contains("change [web] listen"), "{text}");
            let (stopped, runs) = text.split_once("If it runs, it possibly could not take the port").expect("two cases");
            assert!(stopped.contains(start) && runs.ends_with(restart), "{text}");
            assert!(runs.contains("or there is another cause") && runs.contains("web UI not available"), "{text}");
            assert!(runs.contains("tries again, at most 60 s apart"), "{text}");
            for command in ["systemctl", "journalctl"] {
                assert_eq!(text.contains(command), manager == Manager::Systemd, "{text}");
            }
        }
    }

    /// Task 0849 f4: Linux with another init, or in a container, has no `systemctl`.
    #[test]
    fn the_commands_of_systemd_are_only_for_a_system_that_runs_it() {
        let there = tempfile::tempdir().unwrap();
        let linux = cfg!(target_os = "linux");
        assert_eq!(Manager::here(there.path()), if linux { Manager::Systemd } else { Manager::NoService });
        assert_eq!(Manager::here(&there.path().join("none")), Manager::NoService);
    }
}
