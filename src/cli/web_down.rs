//! The one text for "nothing listens where the web UI of the service should be" (task 0830): each
//! `web` command that asks the service uses it. A command cannot see why nothing listens, so the text
//! names both usual causes, each with its step, and never says that one of them is the case.

use std::net::SocketAddr;

/// How a person starts and restarts the service on this system.
#[derive(Clone, Copy)]
enum Manager {
    Systemd,
    /// No service of this name exists there (macOS, Windows): the text names no command.
    NoService,
}

const HERE: Manager = if cfg!(target_os = "linux") { Manager::Systemd } else { Manager::NoService };

/// Nothing listens on `addr`: the causes and the steps.
pub(crate) fn not_listening(addr: SocketAddr) -> String {
    text(addr, HERE)
}

fn text(addr: SocketAddr, manager: Manager) -> String {
    let (start, restart) = match manager {
        Manager::Systemd => ("start it: sudo systemctl start linkwatch", "restart it: sudo systemctl restart linkwatch"),
        Manager::NoService => ("start it", "restart it"),
    };
    format!(
        "The linkwatch service does not answer on {addr}. If the service is stopped, {start}. If it runs, its port was possibly busy \
         when it started, and it does not try again: {restart}. If that does not help, another program can hold the port: stop that \
         program, or change [web] listen in the config and restart the service."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_both_causes_and_a_step_that_this_system_has() {
        let addr: SocketAddr = "127.0.0.1:8080".parse().unwrap();
        for (manager, start, restart) in [
            (Manager::Systemd, "is stopped, start it: sudo systemctl start linkwatch.", "restart it: sudo systemctl restart linkwatch."),
            (Manager::NoService, "is stopped, start it.", "restart it."),
        ] {
            let text = text(addr, manager);
            assert!(text.contains("does not answer on 127.0.0.1:8080") && text.contains("change [web] listen"), "{text}");
            let (stopped, busy) = text.split_once("If it runs, its port was possibly busy when it started").expect("two causes");
            assert!(stopped.contains(start) && busy.contains(restart), "{text}");
            assert_eq!(text.contains("systemctl"), matches!(manager, Manager::Systemd), "{text}");
        }
    }
}
