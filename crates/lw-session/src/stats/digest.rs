//! The words of the opt-in digest (task 0429, docs/design/canary-mark-and-stats.md §2.3 rule 4):
//! period, availability per path, outage count by where, the longest outage, the canary health
//! line and the change, from [`super::stats`] only. No note, SSID, address, point name, journal
//! fact or web link. At most [`DIGEST_MAX_BYTES`].

use super::{Stats, StatsOutage};
use crate::model::daily_summary::DAILY_OUTAGES_MAX;
use lw_core::verdict::text::Lang;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The most bytes of one digest body (§2.3 rule 4): one short ntfy message.
pub const DIGEST_MAX_BYTES: usize = 1024;

/// The title and the body of one digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestText {
    pub title: String,
    pub body: String,
}

/// The words of a layer code, as `verdict.<code>` in the locale files (one word list per language;
/// a code of a newer version stays as it is).
fn place(lang: Lang, o: &StatsOutage) -> String {
    let code = o.verdict.as_str();
    let w = match (lang, o.kind.as_str()) {
        (Lang::En, "observer") => "measuring host",
        (Lang::Uk, "observer") => "пристрій заміру",
        (Lang::En, _) => match code {
            "wifi_problem" => "Wi-Fi",
            "wired_problem" => "cable",
            "router_problem" => "router",
            "line_problem" => "ISP line",
            "internet_problem" => "internet",
            "upstream_problem" => "beyond the router",
            "router_or_beyond" => "router or beyond",
            "dns" => "DNS",
            "mixed" => "mixed",
            _ => "unknown",
        },
        (Lang::Uk, _) => match code {
            "wifi_problem" => "Wi-Fi",
            "wired_problem" => "кабель",
            "router_problem" => "роутер",
            "line_problem" => "лінія провайдера",
            "internet_problem" => "інтернет",
            "upstream_problem" => "за роутером",
            "router_or_beyond" => "роутер або далі",
            "dns" => "DNS",
            "mixed" => "змішано",
            _ => "невідомо",
        },
    };
    w.to_owned()
}

fn pct(v: f64) -> String {
    format!("{v:.2}")
}

/// The digest of `s` in `lang`.
pub fn digest(s: &Stats, lang: Lang) -> DigestText {
    let uk = lang == Lang::Uk;
    let title = if uk {
        format!("linkwatch: підсумок {} – {}", s.from, s.to)
    } else {
        format!("linkwatch: summary {} to {}", s.from, s.to)
    };
    let mut b = String::new();
    let _ = if uk {
        writeln!(b, "Виміряно днів: {} з {} (дні UTC).", s.days.measured, s.days.total)
    } else {
        writeln!(b, "{} of {} days measured (UTC days).", s.days.measured, s.days.total)
    };
    for p in &s.paths {
        let a = p.availability_pct.map_or_else(|| "-".to_owned(), pct);
        let _ = if uk { writeln!(b, "{}: доступність {a}%", p.iface) } else { writeln!(b, "{}: available {a}%", p.iface) };
    }
    let mut by: BTreeMap<String, u32> = BTreeMap::new();
    for o in &s.outages {
        *by.entry(place(lang, o)).or_default() += 1;
    }
    let list: Vec<String> = by.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let n = s.outages.len() as u32 + s.outages_more;
    let _ = if uk { writeln!(b, "Обривів: {n} ({}).", list.join(", ")) } else { writeln!(b, "Outages: {n} ({}).", list.join(", ")) };
    if let Some(o) = s.outages.iter().max_by(|a, b| a.duration_s.total_cmp(&b.duration_s)) {
        let (secs, at) = (o.duration_s.round(), o.start.format("%Y-%m-%d %H:%M UTC"));
        let _ = if uk {
            writeln!(b, "Найдовший: {secs} с, {at}, {}.", place(lang, o))
        } else {
            writeln!(b, "Longest: {secs} s, {at}, {}.", place(lang, o))
        };
    }
    let (net, least, max) = (s.blame.network_s.round(), s.blame.network_s_lower_bound, DAILY_OUTAGES_MAX);
    let _ = match (uk, least) {
        (true, true) => writeln!(b, "Простій мережі: щонайменше {net} с (дні з понад {max} обривами враховано не повністю)."),
        (true, false) => writeln!(b, "Простій мережі: {net} с."),
        (false, true) => writeln!(b, "Network downtime: at least {net} s (days with more than {max} outages are not counted in full)."),
        (false, false) => writeln!(b, "Network downtime: {net} s."),
    };
    let (bad, unknown) = (s.blame.canary_not_healthy_s.round(), s.blame.canary_unknown_s.round());
    let _ = if uk {
        writeln!(b, "Канарка не в нормі: {bad} с; стан канарки невідомий: {unknown} с (не враховано як збої мережі).")
    } else {
        writeln!(b, "Canary not healthy: {bad} s; health unknown: {unknown} s (not counted as network downtime).")
    };
    match &s.change {
        Some(c) => {
            for p in &c.paths {
                let _ = if uk {
                    writeln!(b, "{}: було {}%, тепер {}%.", p.iface, pct(p.before_pct), pct(p.now_pct))
                } else {
                    writeln!(b, "{}: was {}%, now {}%.", p.iface, pct(p.before_pct), pct(p.now_pct))
                };
            }
        }
        None => b.push_str(if uk { "Зміна: замало даних.\n" } else { "Change: not enough data.\n" }),
    }
    DigestText { title, body: cut(b) }
}

/// The body cut at [`DIGEST_MAX_BYTES`] on a character edge.
fn cut(mut b: String) -> String {
    if b.len() > DIGEST_MAX_BYTES {
        let mut end = DIGEST_MAX_BYTES;
        while !b.is_char_boundary(end) {
            end -= 1;
        }
        b.truncate(end);
    }
    b
}
