//! `linkwatch web open` (task 0567, docs/design/home-mode.md §5): the service makes a sign-in link
//! that works once, in a browser on this computer. The same way as `web approve`: HTTP to the
//! service's own listener with the owner token, which is never printed. The command starts no
//! browser: other users of the computer can read the address in the list of processes.

use super::web_approve::{Host, error_text, field, reach, say};
use lw_config::{Config, Web};
use std::io::Write;

/// The command with the real token file; `Ok(false)` is exit code 1.
pub(crate) fn main(cfg: &Config) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(run(&cfg.web, &Host::real(&cfg.data_dir), &mut stdout.lock(), &mut stderr.lock()))
}

/// Prints the link; false is exit code 1. The link names the address that [`reach`] checked, never
/// `localhost`: another user can hold that name on the other IP version.
pub(crate) fn run(web: &Web, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let Some(service) = reach(web, host, err) else { return false };
    let answer = match service.exchange("POST", "/api/host/link", Some("{}")) {
        Ok(a) => a,
        Err(e) => {
            say(err, &e);
            return false;
        }
    };
    if answer.status == 404 {
        say(err, "error: the running service is older than this command: sudo systemctl restart linkwatch");
        return false;
    }
    let link = (answer.status == 200).then(|| serde_json::from_str::<serde_json::Value>(&answer.body).ok()).flatten();
    let life = link.as_ref().and_then(|v| v.get("life_s")?.as_u64());
    let code = link.as_ref().map(|v| field(v, "code")).filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric()));
    let (Some(code), Some(life)) = (code, life) else {
        error_text(service.addr, &answer, err);
        return false;
    };
    say(out, &format!("Open this link in a browser on this computer. It works once, for {life} seconds:"));
    say(out, &format!("  http://{}/open?code={code}", service.addr));
    say(out, "No screen on this computer? Give another device full access: sudo linkwatch web approve <code of the new device>");
    true
}

// Another OS has no socket tables: there the command always refuses (`lw_check::service_socket`).
#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
