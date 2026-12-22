//! The part of the sign-in page for a browser on the measuring computer (task 0567,
//! docs/design/home-mode.md §5, §8 item 8): the command that signs it in, and why a link did not.

use crate::Peer;
use crate::signin::Lang;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

const OPEN_COMMAND: &str = "sudo linkwatch web open";

/// Why `/open` signed nobody in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkProblem {
    /// The code is not that of the link of now: used, too old, replaced or wrong.
    Over,
    /// The browser is not on the measuring computer.
    Elsewhere,
}

struct Texts {
    title: &'static str,
    confirm: &'static str,
    /// Around the address, for a page at `localhost`.
    address: [&'static str; 2],
    over: &'static str,
    elsewhere: &'static str,
}

const EN: Texts = Texts {
    title: "Sign in on this computer",
    confirm: "Confirm that this is your computer. Run this command and open the link that it shows:",
    address: ["Are you signed in on this computer already? Open", "and not localhost: a sign-in belongs to one address."],
    over: "This link no longer works: it was used, it is too old, or there is a newer one. Run the command again: sudo linkwatch web open",
    elsewhere: "This link works only in a browser on the measuring computer.",
};

const UK: Texts = Texts {
    title: "Вхід на цьому комп'ютері",
    confirm: "Підтвердьте, що це ваш комп'ютер. Виконайте команду й відкрийте посилання, яке вона покаже:",
    address: ["Уже входили на цьому комп'ютері? Відкрийте", "замість localhost: вхід діє лише для однієї адреси."],
    over: "Це посилання більше не діє: його вже використали, воно застаріло або є новіше. Виконайте команду ще раз: sudo linkwatch web open",
    elsewhere: "Це посилання діє лише в браузері на вимірювальному комп'ютері.",
};

fn texts(lang: Lang) -> &'static Texts {
    if lang == Lang::Uk { &UK } else { &EN }
}

impl LinkProblem {
    pub(crate) fn text(self, lang: Lang) -> &'static str {
        match self {
            Self::Over => texts(lang).over,
            Self::Elsewhere => texts(lang).elsewhere,
        }
    }
}

/// The name and the port of a `Host` value; an IPv6 address without its brackets.
fn name_and_port(host: &str) -> (&str, Option<u16>) {
    let (name, rest) = match host.strip_prefix('[') {
        Some(v6) => v6.split_once(']').unwrap_or((v6, "")),
        None => host.find(':').map_or((host, ""), |i| host.split_at(i)),
    };
    (name, rest.strip_prefix(':').and_then(|p| p.parse().ok()))
}

/// Whether `host` names the computer of the browser itself: `localhost` or a loopback address.
pub(crate) fn loopback_name(host: &str) -> bool {
    let (name, _) = name_and_port(host);
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// The block for a host peer at a loopback name; None for every other request. At `localhost` it
/// also names the loopback address: another local user can hold `localhost` on the other IP version,
/// and the link of the command, so also the key, belongs to the address. No redirect: a proxy can
/// send `Host: localhost`.
pub(crate) fn block(lang: Lang, host: &str, peer: Peer) -> Option<String> {
    if !peer.at_host() || !loopback_name(host) {
        return None;
    }
    let t = texts(lang);
    let (name, port) = name_and_port(host);
    let address = if name.eq_ignore_ascii_case("localhost") {
        let ip = peer.local.map(|l| l.to_canonical()).filter(IpAddr::is_loopback).unwrap_or(Ipv4Addr::LOCALHOST.into());
        let url = format!("http://{}/", SocketAddr::new(ip, port.unwrap_or(80)));
        format!("\n<p class=\"small\">{} <a href=\"{url}\">{url}</a> {}</p>", t.address[0], t.address[1])
    } else {
        String::new()
    };
    Some(format!(
        "<section id=\"host\">\n<h2>{}</h2>\n<p>{}</p>\n<pre><code>{OPEN_COMMAND}</code></pre>{address}\n</section>\n",
        t.title, t.confirm
    ))
}
