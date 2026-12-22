//! `linkwatch web revoke <name>|--all`, `web devices` and `web guests` (tasks 0443, 0566,
//! docs/design/home-mode.md §3): end or list the keys of the browsers. The same way as
//! `web approve`: HTTP to the service's own listener with the owner token, which is never printed.

use super::web_approve::{Answer, Host, error_text, field, printable, reach, say};
use lw_config::{Config, Web};
use std::io::Write;
use std::net::SocketAddr;

/// Which keys `web revoke` ends.
pub(crate) enum Revoke<'a> {
    Name(&'a str),
    /// Every key but those of the browsers on this computer.
    All,
}

/// `web revoke` with the real token file; `Ok(false)` is exit code 1.
pub(crate) fn revoke_main(cfg: &Config, which: &Revoke<'_>) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(revoke(&cfg.web, which, &Host::real(&cfg.data_dir), &mut stdout.lock(), &mut stderr.lock()))
}

/// Which keys a list shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// `web devices`.
    All,
    /// `web guests`: view-only keys.
    Guests,
}

/// `web devices` or `web guests` with the real token file.
pub(crate) fn list_main(cfg: &Config, show: Show) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(list(&cfg.web, show, &Host::real(&cfg.data_dir), &mut stdout.lock(), &mut stderr.lock()))
}

/// Ends one key or all; false is exit code 1. A bad name sends nothing.
pub(crate) fn revoke(web: &Web, which: &Revoke<'_>, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let body = match which {
        Revoke::Name(n) if lw_config::guests::name_ok(n) => format!(r#"{{"name":"{n}"}}"#),
        Revoke::Name(_) => {
            say(err, "error: a device name has 1 to 32 characters of a-z, 0-9 and -; list them: sudo linkwatch web devices");
            return false;
        }
        Revoke::All => r#"{"all":true}"#.to_string(),
    };
    let Some(service) = reach(web, host, err) else { return false };
    let answer = match service.exchange("POST", "/api/credentials/revoke", Some(&body)) {
        Ok(a) => a,
        Err(e) => {
            say(err, &e);
            return false;
        }
    };
    match (answer.status, which) {
        (200, Revoke::Name(n)) => {
            say(out, &format!("Revoked {n}: its browser gets the sign-in page at the next request."));
            let count = serde_json::from_str::<serde_json::Value>(&answer.body).ok().and_then(|v| v.get("revoked")?.as_u64());
            if let Some(more) = count.and_then(|n| n.checked_sub(1)).filter(|n| *n > 0) {
                say(out, &format!("Also revoked the view-only devices that it approved: {more}."));
            }
        }
        (200, Revoke::All) => {
            say(out, "Revoked every device and every older sign-in: their browsers get the sign-in page at the next request.");
            say(
                out,
                "Browsers on this computer (web open) stay signed in, but not when the key file was not valid: then every browser is signed out. \
                 See who is signed in: sudo linkwatch web devices",
            );
            let answer = serde_json::from_str::<serde_json::Value>(&answer.body).unwrap_or_default();
            if answer["everyone_stays"] == true {
                say(
                    err,
                    "error: full access for everyone on the home network is still on, because its record was not saved: each device there \
                     still gets in. See the reason: sudo linkwatch check. Then turn it off: sudo linkwatch web home everyone off",
                );
                return false;
            }
        }
        (404, Revoke::Name(n)) => {
            say(err, &format!("No device named {n}. List them: sudo linkwatch web devices"));
            return false;
        }
        _ => {
            error_text(service.addr, &answer, err);
            return false;
        }
    }
    true
}

/// Lists the keys; false is exit code 1.
pub(crate) fn list(web: &Web, show: Show, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let Some(service) = reach(web, host, err) else { return false };
    match service.exchange("GET", "/api/credentials", None) {
        Ok(a) => listed(service.addr, show, &a, out, err),
        Err(e) => {
            say(err, &e);
            false
        }
    }
}

fn listed(addr: SocketAddr, show: Show, a: &Answer, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let list = (a.status == 200).then(|| serde_json::from_str::<Vec<serde_json::Value>>(&a.body).ok()).flatten();
    let Some(mut list) = list else {
        error_text(addr, a, err);
        return false;
    };
    list.retain(|k| show == Show::All || field(k, "kind") == "view");
    let (none, head) = match show {
        Show::All => (
            "No device has its own sign-in yet. Approve a browser: sudo linkwatch web approve <code>, or sign in on this computer: \
             sudo linkwatch web open",
            "Devices that are signed in (end one: sudo linkwatch web revoke <name>):",
        ),
        Show::Guests => (
            "No guests. Approve a browser with view-only access: sudo linkwatch web approve <code> --view",
            "Guests with view-only access (end one: sudo linkwatch web revoke <name>):",
        ),
    };
    say(out, if list.is_empty() { none } else { head });
    list.iter().for_each(|k| say(out, &row(k, show)));
    true
}

/// One key: the name, the access, the browser, the dates, and how it was made.
fn row(k: &serde_json::Value, show: Show) -> String {
    let text = |key: &str| Some(printable(field(k, key))).filter(|t| !t.is_empty());
    let mut parts = vec![text("name").unwrap_or_default()];
    if show == Show::All {
        parts.push(
            match field(k, "kind") {
                "view" => "view only",
                "host" => "full access, this computer",
                _ => "full access",
            }
            .into(),
        );
    }
    parts.extend(text("label"));
    parts.push(format!("since {}", text("created").unwrap_or_default()));
    parts.push(text("expires").map_or_else(|| "no end date until the clock is synced".into(), |t| format!("until {t}")));
    parts.extend(text("last_used").map(|t| format!("last used {t}")));
    parts.extend(text("approved_by").map(|t| format!("approved by {t}")));
    parts.push(format!("({})", text("made_by").unwrap_or_default()));
    format!("  {}", parts.join("  "))
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
