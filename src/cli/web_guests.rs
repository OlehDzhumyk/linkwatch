//! `linkwatch web revoke <name>|--all` and `linkwatch web guests` (task 0443 step 3,
//! docs/design/web-pairing.md §8): end or list the guest (view-only) credentials. The same way as
//! `web approve`: HTTP to the service's own listener with the owner token, which is never printed.

use super::web_approve::{Answer, Host, error_text, exchange, field, printable, reach, request, say};
use lw_config::Web;
use std::io::Write;
use std::net::SocketAddr;

/// Which guests `web revoke` ends.
pub(crate) enum Revoke<'a> {
    Name(&'a str),
    All,
}

/// `web revoke` with the real token file; `Ok(false)` is exit code 1.
pub(crate) fn revoke_main(web: &Web, which: &Revoke<'_>) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(revoke(web, which, &Host::real(), &mut stdout.lock(), &mut stderr.lock()))
}

/// `web guests` with the real token file.
pub(crate) fn list_main(web: &Web) -> anyhow::Result<bool> {
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    Ok(list(web, &Host::real(), &mut stdout.lock(), &mut stderr.lock()))
}

/// Ends one guest or all; false is exit code 1. A bad name sends nothing.
pub(crate) fn revoke(web: &Web, which: &Revoke<'_>, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let body = match which {
        Revoke::Name(n) if lw_config::guests::name_ok(n) => format!(r#"{{"name":"{n}"}}"#),
        Revoke::Name(_) => {
            say(err, "error: a guest name has 1 to 32 characters of a-z, 0-9 and -; list them: sudo linkwatch web guests");
            return false;
        }
        Revoke::All => r#"{"all":true}"#.to_string(),
    };
    let Some((token, addr)) = reach(web, host, err) else { return false };
    let answer = match exchange(addr, &request("POST", "/api/credentials/revoke", addr, &token, Some(&body))) {
        Ok(a) => a,
        Err(e) => {
            say(err, &e);
            return false;
        }
    };
    match (answer.status, which) {
        (200, Revoke::Name(n)) => say(out, &format!("Revoked {n}: its browser gets the sign-in page at the next request.")),
        (200, Revoke::All) => say(out, "Revoked every guest: their browsers get the sign-in page at the next request."),
        (404, Revoke::Name(n)) => {
            say(err, &format!("No guest named {n}. List them: sudo linkwatch web guests"));
            return false;
        }
        _ => {
            error_text(addr, &answer, err);
            return false;
        }
    }
    true
}

/// Lists the guests; false is exit code 1.
pub(crate) fn list(web: &Web, host: &Host, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let Some((token, addr)) = reach(web, host, err) else { return false };
    match exchange(addr, &request("GET", "/api/credentials", addr, &token, None)) {
        Ok(a) => listed(addr, &a, out, err),
        Err(e) => {
            say(err, &e);
            false
        }
    }
}

fn listed(addr: SocketAddr, a: &Answer, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let list = (a.status == 200).then(|| serde_json::from_str::<Vec<serde_json::Value>>(&a.body).ok()).flatten();
    let Some(list) = list else {
        error_text(addr, a, err);
        return false;
    };
    if list.is_empty() {
        say(out, "No guests. Approve a browser with view-only access: sudo linkwatch web approve <code> --view");
        return true;
    }
    say(out, "Guests with view-only access (end one: sudo linkwatch web revoke <name>):");
    for g in &list {
        let (name, created, how) = (printable(field(g, "name")), printable(field(g, "created")), printable(field(g, "made_by")));
        say(out, &format!("  {name}  since {created}  ({how})"));
    }
    true
}

#[cfg(test)]
mod tests;
