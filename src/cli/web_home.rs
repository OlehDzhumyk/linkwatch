//! `linkwatch web home`, `web home on`, `web home off` (task 0571, docs/design/home-mode.md §8.3) and
//! `web home everyone on|off` (task 0576): show the home network, set it, turn home mode off, or give full
//! access to everyone on the home network. The same way as `web approve`: HTTP to the
//! service's own listener with the owner token, which is never printed. The rules and the reasons are of
//! the service; the command words the state.

use super::web_approve::{Answer, Host, OLDER_SERVICE, error_text, field, reach, say};
use super::web_token::{Io, typed_yes};
use lw_config::{Config, Web};
use serde_json::Value;

const PATH: &str = "/api/home";
/// The most characters of a value of the network that are printed. A Wi-Fi name has at most 32 bytes.
const VALUE_CHARS: usize = 64;
/// The most characters of a reason of the service that are printed.
const REASON_CHARS: usize = 400;

pub(crate) enum Action {
    Show,
    /// `yes`: do not ask.
    On {
        yes: bool,
    },
    Off,
    /// `yes`: do not ask.
    EveryoneOn {
        yes: bool,
    },
    EveryoneOff,
}

/// The command with the real token file and the standard streams; `Ok(false)` is exit code 1.
pub(crate) fn main(cfg: &Config, action: &Action) -> anyhow::Result<bool> {
    let (stdout, stderr, stdin) = (std::io::stdout(), std::io::stderr(), std::io::stdin());
    let mut io = Io { out: &mut stdout.lock(), err: &mut stderr.lock(), input: &mut stdin.lock() };
    Ok(run(&cfg.web, action, &Host::real(&cfg.data_dir), &mut io))
}

/// Runs the command; false is exit code 1.
pub(crate) fn run(web: &Web, action: &Action, host: &Host, io: &mut Io) -> bool {
    let Some(service) = reach(web, host, io.err) else { return false };
    let ask = |body: Option<&str>, io: &mut Io| {
        let answer = service.exchange(if body.is_some() { "POST" } else { "GET" }, PATH, body);
        match answer.and_then(|a| home_of(a).map_err(|a| failed(service.addr, &a))) {
            Ok(v) => Some(v),
            Err(why) => {
                say(io.err, why.trim_end());
                None
            }
        }
    };
    match action {
        Action::Show => ask(None, io).is_some_and(|v| {
            show(&v, io);
            true
        }),
        Action::Off => ask(Some(r#"{"on":false}"#), io).is_some_and(|_| {
            say(io.out, "Home mode is off. The devices that you let in stay signed in until the end date of their access.");
            true
        }),
        Action::On { yes } => {
            let Some(v) = ask(None, io) else { return false };
            let Some(seen) = question(&v, io) else { return false };
            if !agreed(*yes, io) {
                return false;
            }
            let body = serde_json::json!({ "on": true, "seen": seen }).to_string();
            ask(Some(&body), io).is_some_and(|_| {
                say(io.out, "Home mode is on. At home linkwatch does not ask again for devices that you already let in.");
                if everyone(&v) {
                    say(io.out, "Full access for everyone is off now. Turn it on again: sudo linkwatch web home everyone on");
                }
                say(io.out, "A new device still asks once. Turn it off: sudo linkwatch web home off");
                true
            })
        }
        Action::EveryoneOff => ask(Some(r#"{"everyone":false}"#), io).is_some_and(|_| {
            say(io.out, "Full access for everyone is off. A device without its own sign-in gets the sign-in page at its next request.");
            true
        }),
        Action::EveryoneOn { yes } => {
            let Some(v) = ask(None, io) else { return false };
            let Some(seen) = question_everyone(&v, io) else { return false };
            if !agreed(*yes, io) {
                return false;
            }
            let body = serde_json::json!({ "everyone": true, "seen": seen }).to_string();
            ask(Some(&body), io).is_some_and(|v| {
                say(io.out, "Full access for everyone on your home network is on. It starts in some seconds.");
                if field(&v, "state") != "home" {
                    say(io.out, "This computer is not at home now, so no device gets in without a sign-in until it is.");
                }
                say(io.out, "Turn it off: sudo linkwatch web home everyone off");
                true
            })
        }
    }
}

/// The person agrees: `--yes`, or a typed `yes`.
fn agreed(yes: bool, io: &mut Io) -> bool {
    let agreed = yes || typed_yes(io);
    if !agreed {
        say(io.err, "nothing changed");
    }
    agreed
}

/// Full access for everyone is on.
fn everyone(v: &Value) -> bool {
    v["everyone"] == true
}

/// The state in an answer of the service; the answer itself when it has none.
fn home_of(a: Answer) -> Result<Value, Answer> {
    let v = (a.status == 200).then(|| serde_json::from_str::<Value>(&a.body).ok()).flatten();
    v.filter(|v| v.get("details").is_some_and(Value::is_object) && !field(v, "state").is_empty()).ok_or(a)
}

fn failed(addr: std::net::SocketAddr, a: &Answer) -> String {
    let reason = serde_json::from_str::<Value>(&a.body).ok().map(|v| printed(field(&v, "error"), REASON_CHARS)).unwrap_or_default();
    match a.status {
        404 => OLDER_SERVICE.into(),
        409 if !reason.is_empty() => format!("error: {reason}"),
        500 if !reason.is_empty() => format!("error: the service did not save the change: {reason}"),
        _ => {
            let mut text = Vec::new();
            error_text(addr, a, &mut text);
            String::from_utf8_lossy(&text).into_owned()
        }
    }
}

/// Text of the network for a terminal: letters of every language, no control or format characters. The
/// name of a Wi-Fi comes from whoever runs the access point.
fn printed(text: &str, max: usize) -> String {
    let shown = |c: char| if c.is_alphanumeric() || c.is_ascii_graphic() || c == ' ' { c } else { '?' };
    text.chars().take(max).map(shown).collect()
}

fn value(v: &Value, key: &str) -> String {
    printed(field(v, key), VALUE_CHARS)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// `Wi-Fi "A" or "B"`; None for a home without a Wi-Fi.
fn names(v: &Value) -> Option<String> {
    let names: Vec<_> = list(v, "ssids").iter().filter_map(Value::as_str).map(|n| format!("\"{}\"", printed(n, VALUE_CHARS))).collect();
    (!names.is_empty()).then(|| format!("Wi-Fi {}", names.join(" or ")))
}

/// The router and the Wi-Fi names of a record or an offer.
fn network(v: &Value) -> String {
    let router = format!("router {}", value(v, "router_mac"));
    names(v).map_or_else(|| format!("{router}, cable only"), |n| format!("{router}, {n}"))
}

/// The line of the saved home network.
fn saved(d: &Value) -> String {
    let day = value(&d["saved"], "confirmed");
    let day = if day.is_empty() { day } else { format!(" (confirmed {day})") };
    format!("Home network: {}{day}", network(&d["saved"]))
}

/// `web home`: the state, the saved network, and each network of now with the reason of the service.
fn show(v: &Value, io: &mut Io) {
    let d = &v["details"];
    let bad_file = d["bad_file"] == true;
    say(
        io.out,
        match field(v, "state") {
            _ if bad_file => "Home mode is off: the file of the home network is not valid (see: sudo linkwatch check).",
            "off" => "Home mode is off.",
            "home" => "Home mode is on. This computer is at home.",
            "router_changed" => "Home mode is on, but the router is different, so this does not count as home.",
            "away" => "Home mode is on. This computer is not in the home network now.",
            _ => "Home mode is on, but linkwatch does not know now if this computer is at home.",
        },
    );
    if everyone(v) {
        say(io.out, "Full access for everyone is ON: each device on the home network has full access without a sign-in.");
        say(io.out, "  Turn it off: sudo linkwatch web home everyone off");
    }
    if d["saved"].is_object() {
        say(io.out, &saved(d));
    }
    now(d, io, false);
    let command = "sudo linkwatch web home on";
    match (d["offer"].is_object(), field(&d["offer"], "change")) {
        (false, _) | (true, "same") => {}
        (true, "first") => say(io.out, &format!("Make the network of now your home: {command}")),
        (true, "new_router") => say(io.out, &format!("Did you replace the router? Then confirm the new one: {command}")),
        (true, _) => say(io.out, &format!("Make the network of now your home instead: {command}")),
    }
}

/// The network of each path now. A path at home shows why it cannot be saved only with `to_save`: that says
/// nothing about its state.
fn now(d: &Value, io: &mut Io, to_save: bool) {
    if list(d, "networks").is_empty() {
        say(io.out, "No network is known now. If the service started just now, run the command again in some seconds.");
        return;
    }
    say(io.out, "Networks now:");
    for n in list(d, "networks") {
        let kind = match (field(n, "role"), n["ssid"].is_string()) {
            ("wifi", true) => format!("Wi-Fi \"{}\"", value(n, "ssid")),
            ("wifi", false) => "Wi-Fi".into(),
            ("ethernet", _) => "cable".into(),
            (role, _) => printed(role, VALUE_CHARS),
        };
        let router = match (value(n, "router_ip"), value(n, "router_mac")) {
            (ip, _) if ip.is_empty() => "no router".into(),
            (ip, mac) if mac.is_empty() => format!("router {ip}"),
            (ip, mac) => format!("router {ip} ({mac})"),
        };
        let state = match field(n, "state") {
            "off" => "",
            "home" => ": home",
            "router_changed" => ": another router",
            "away" => ": not home",
            _ => ": not known",
        };
        say(io.out, &format!("  {} ({kind}), {router}{state}", value(n, "iface")));
        let reason = printed(field(n, "reason"), REASON_CHARS);
        if !reason.is_empty() && (to_save || field(n, "state") != "home") {
            say(io.out, &format!("    {reason}"));
        }
    }
}

/// Shows the network of now as the question of `web home on` and gives its `seen`. None: no path can be a
/// home; the reasons are printed.
fn question(v: &Value, io: &mut Io) -> Option<String> {
    let d = &v["details"];
    let offer = &d["offer"];
    let seen = field(offer, "seen");
    if seen.is_empty() {
        now(d, io, true);
        say(io.err, "error: no network can be your home now; nothing changed");
        return None;
    }
    let old = || network(&d["saved"]);
    match field(offer, "change") {
        "first" => {}
        "same" => say(io.out, "This is your home network already."),
        "new_router" => {
            say(io.out, "The Wi-Fi name is the same, but the router is different. Confirm only if you replaced it.");
            say(io.out, &format!("  Home until now: {}", old()));
        }
        _ => {
            say(io.out, "This is another network than your home.");
            say(io.out, &format!("  Home until now: {}", old()));
        }
    }
    say(io.out, &format!("  Network now: {}", network(offer)));
    if everyone(v) {
        say(io.out, "Full access for everyone is on now. This turns it off, also for the same network.");
    }
    say(io.out, "Make this network your home? New devices still ask once.");
    Some(seen.to_string())
}

/// Shows what `web home everyone on` opens, and to whom; gives the `seen` of the saved home. None: home mode
/// is off, or the service does not know this choice.
fn question_everyone(v: &Value, io: &mut Io) -> Option<String> {
    let d = &v["details"];
    if v["everyone"].is_null() {
        say(io.err, OLDER_SERVICE);
        return None;
    }
    if !d["saved"].is_object() {
        say(io.err, "error: this needs home mode: turn it on first: sudo linkwatch web home on");
        return None;
    }
    say(io.out, &saved(d));
    say(io.out, "Every device on this network gets full access without a sign-in: it reads everything and controls the measurement.");
    say(io.out, "That is also a guest, a TV or a camera, and a device that you revoked.");
    say(io.out, "A proxy or a VPN box on this network can give the same access to its users outside.");
    say(io.out, "Give full access to everyone on this network?");
    Some(field(&d["saved"], "seen").to_string())
}

// Another OS has no socket tables: there the command always refuses (`lw_check::service_socket`).
#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
