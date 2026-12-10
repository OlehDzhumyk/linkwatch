//! A check line with its words (task 0479): the [`Item`] in English, which the start check and the
//! web read, and the phrases that print it in another language.

use crate::text::{Lang, Phrase};
use crate::{Item, Level};

/// One check line. It reads as its English [`Item`]; [`Line::localized`] gives it in a language.
#[derive(Debug, Clone)]
pub struct Line {
    item: Item,
    name: Phrase,
    detail: Phrase,
    fix: Option<Phrase>,
}

/// A line of `check`. The words come from the tables of `text/*.rs`.
pub(crate) fn item(level: Level, name: Phrase, detail: Phrase, fix: Option<Phrase>) -> Line {
    let item = Item {
        code: "",
        level,
        name: name.render(Lang::En),
        detail: detail.render(Lang::En),
        fix: fix.as_ref().map(|f| f.render(Lang::En)),
    };
    Line { item, name, detail, fix }
}

impl Line {
    /// Sets the readiness code.
    pub(crate) fn code(mut self, code: &'static str) -> Self {
        self.item.code = code;
        self
    }

    pub(crate) fn set_code(&mut self, code: &'static str) {
        self.item.code = code;
    }

    pub(crate) fn set_fix(&mut self, fix: Phrase) {
        self.item.fix = Some(fix.render(Lang::En));
        self.fix = Some(fix);
    }

    /// The item with the words of `lang`: the same code and level.
    pub fn localized(&self, lang: Lang) -> Item {
        if lang == Lang::En {
            return self.item.clone();
        }
        Item {
            code: self.item.code,
            level: self.item.level,
            name: self.name.render(lang),
            detail: self.detail.render(lang),
            fix: self.fix.as_ref().map(|f| f.render(lang)),
        }
    }

    pub fn into_item(self) -> Item {
        self.item
    }
}

impl std::ops::Deref for Line {
    type Target = Item;

    fn deref(&self) -> &Item {
        &self.item
    }
}

impl std::borrow::Borrow<Item> for Line {
    fn borrow(&self) -> &Item {
        &self.item
    }
}

/// The English items of `lines`, for the start check and the web.
pub(crate) fn items(lines: Vec<Line>) -> Vec<Item> {
    lines.into_iter().map(Line::into_item).collect()
}
