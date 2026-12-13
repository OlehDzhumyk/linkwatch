//! Pack text for a [`Msg`] and for state and cause codes. The Ukrainian text is the one of the
//! web UI (`locale_uk.ts`): the pack and the page cannot say different things.

use crate::SupportLang;
use crate::model::Msg;
use std::collections::HashMap;
use std::sync::LazyLock;

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;

static UK: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| parse(include_str!("../../../../src/web/ui/src/locale_uk.ts")));

/// The `"key": "value",` lines of a locale file.
fn parse(source: &'static str) -> HashMap<&'static str, String> {
    source
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().strip_prefix('"')?.split_once("\": \"")?;
            let value = value.strip_suffix(',').unwrap_or(value).strip_suffix('"')?;
            Some((key, value.replace("\\\"", "\"").replace("\\\\", "\\")))
        })
        .collect()
}

fn uk(key: &str) -> Option<&'static str> {
    UK.get(key).map(String::as_str)
}

/// `{name}` replaced by the argument; `None` when an argument is missing.
fn fill(template: &str, arg: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut parts = template.split('{');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let (name, rest) = part.split_once('}')?;
        out.push_str(&arg(name)?);
        out.push_str(rest);
    }
    Some(out)
}

/// An argument that is itself an English word or code.
fn uk_arg(code: &str, name: &str, value: &str) -> String {
    let word = match (name, value) {
        ("role", "ethernet") => uk("role.ethernet"),
        ("role", "wifi") => Some("Wi-Fi"),
        ("c1" | "c2", "true") if code == "c_link" => Some("є"),
        ("c1" | "c2", "false") if code == "c_link" => Some("немає"),
        ("reason", "unknown") => Some("невідома"),
        ("band", "unknown band") => Some("невідомий діапазон"),
        ("alert", kind) => host_alert_uk(kind),
        _ => None,
    };
    match word {
        Some(w) => w.to_string(),
        None if code == "f_bands" && name == "list" => value.replace(" vs ", " проти "),
        None => value.to_string(),
    }
}

/// `HostAlertKind::as_str` in Ukrainian.
fn host_alert_uk(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "high_cpu" => "високе навантаження процесора",
        "low_memory" => "мало пам'яті",
        "driver_reset" => "скидання драйвера",
        "driver_reset_soft" => "м'яке скидання драйвера (слабка ознака)",
        "wifi_power_save" => "енергозбереження Wi-Fi",
        "undervoltage" => "низька напруга",
        "thermal_throttle" => "тепловий троттлінг",
        "clock_unsynced" => "годинник не синхронізовано",
        "ac_power_lost" => "перехід на живлення від батареї",
        "ac_power_back" => "повернення живлення від мережі",
        "vpn_up" => "VPN-тунель увімкнено",
        "vpn_down" => "VPN-тунель вимкнено",
        "other" => "інше",
        _ => return None,
    })
}

/// The sentence of `m` in the pack language. The message code selects the Ukrainian text; a code
/// without one, or with a missing argument, keeps the English text.
pub fn message(lang: SupportLang, m: &Msg) -> String {
    if lang == SupportLang::En {
        return m.text.clone();
    }
    let arg = |name: &str| m.args.get(name).map(|v| uk_arg(&m.code, name, v));
    let Some(text) = uk(&format!("m.{}", m.code)).and_then(|t| fill(t, arg)) else {
        return m.text.clone();
    };
    // The analyzer repeats an observer note as a finding with this prefix.
    if m.code.starts_with("o_") && m.text.starts_with("Observer: ") { format!("Спостерігач: {text}") } else { text }
}

/// The name of a path state code. English keeps the code.
pub fn state_name(lang: SupportLang, code: &str) -> &str {
    name_of(lang, "pstate", code)
}

/// The name of a layer verdict code. English keeps the code.
pub fn cause_name(lang: SupportLang, code: &str) -> &str {
    name_of(lang, "verdict", code)
}

fn name_of<'a>(lang: SupportLang, group: &str, code: &'a str) -> &'a str {
    match lang {
        SupportLang::En => code,
        SupportLang::Uk => uk(&format!("{group}.{code}")).unwrap_or(code),
    }
}
