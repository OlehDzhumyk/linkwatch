//! Headline copy of the support report: the localized `verdict::headline`.

use crate::SupportLang;
use crate::verdict::text::{self, Lang};

pub use crate::verdict::text::ROUTER_NOT_EXCLUDED_UK;

/// The headline sentence of `verdict::headline` in the pack language. The words live in one
/// catalogue (`verdict::text`, task 0420); the pack only picks the language.
pub fn headline_text(lang: SupportLang, h: &crate::verdict::Headline) -> String {
    text::localized(text_lang(lang), h)
}

/// The catalogue language of a pack language.
fn text_lang(lang: SupportLang) -> Lang {
    match lang {
        SupportLang::En => Lang::En,
        SupportLang::Uk => Lang::Uk,
    }
}
