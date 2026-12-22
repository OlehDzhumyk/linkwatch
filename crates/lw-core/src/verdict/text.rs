//! The words of every headline in each language (task 0420): the one catalogue that the support
//! pack, the outage alert and the web report read.
//!
//! English is [`Headline::text`] itself, made by the rule that picks the code. Ukrainian is the
//! web UI text `vc.<code>` (`crate::locale`), filled with the arguments of the headline; a code
//! without a Ukrainian text, or with a missing argument, falls back to English.

use super::Headline;
use super::evidence::EVERY_POINT_BUSY;
use super::single::ADVICE_SECOND_PATH;
use crate::locale::{fill, uk};

/// The language of a headline sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Uk,
}

/// The stall sentence of the outage alert. The page words the same fact differently
/// (`vc.live_host_stalled`), so this one code has a text of its own.
const HOST_STALLED_UK: &str = "Вимірювальний пристрій гальмував; його проби могли не дочекатися відповіді через сам пристрій. Шляхи показують «{layer}», але збій мережі не підтверджено.";

/// What an evidence sentence says instead of its full stop when every point is polluted.
const EVERY_POINT_BUSY_UK: &str = ". Усі точки вимірювання були перевантажені.";

/// The sentence of `h` in `lang`.
pub fn localized(lang: Lang, h: &Headline) -> String {
    match lang {
        Lang::En => h.text.clone(),
        Lang::Uk => ukrainian(h).unwrap_or_else(|| h.text.clone()),
    }
}

fn ukrainian(h: &Headline) -> Option<String> {
    let template = if h.code == "live_host_stalled" { HOST_STALLED_UK } else { uk(&format!("vc.{}", h.code))? };
    let text = fill(template, |name| argument(h, name))?;
    if h.args.contains_key(EVERY_POINT_BUSY) {
        return Some(format!("{}{EVERY_POINT_BUSY_UK}", text.trim_end_matches('.')));
    }
    Some(text)
}

/// The words of one `{name}` of a headline text, as `verdictSentence` of the page (`report.ts`)
/// makes them: a clause, the name of a layer, or the argument itself.
fn argument(h: &Headline, name: &str) -> Option<String> {
    let arg = |k: &str| h.args.get(k).map(String::as_str);
    match name {
        "inconclusive_clause" => match arg("inconclusive") {
            Some(n) => fill(uk("report.single_inconclusive")?, |_| Some(n.to_string())),
            None => Some(String::new()),
        },
        "advice_clause" => {
            let second = arg("advice") == Some(ADVICE_SECOND_PATH);
            uk(if second { "report.single_advice_second" } else { "report.single_advice_cable" }).map(String::from)
        }
        "layer" => arg("layer").map(|code| uk(&format!("verdict.{code}")).map_or_else(|| code.to_string(), lower_first)),
        _ => arg(name).map(String::from),
    }
}

/// A label with a small first letter, for the middle of a sentence.
fn lower_first(label: &str) -> String {
    let mut chars = label.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// [`super::ROUTER_NOT_EXCLUDED`] in Ukrainian: `hero.one_path` of the page.
pub fn router_not_excluded_uk() -> &'static str {
    uk("hero.one_path").unwrap_or(super::ROUTER_NOT_EXCLUDED)
}
