//! Task 0479: every text of `check` has Ukrainian words, with the same slots as the English ones,
//! and the Ukrainian is never Russian.

use super::*;

/// Letters that Ukrainian does not have (Russian ones), as escapes so the UI letter check passes.
const RUSSIAN_LETTERS: [char; 8] = ['\u{044B}', '\u{042B}', '\u{044D}', '\u{042D}', '\u{044A}', '\u{042A}', '\u{0451}', '\u{0401}'];
/// Common Russian words that are not Ukrainian words.
const RUSSIAN_WORDS: [&str; 11] = ["и", "нет", "что", "\u{044D}то", "если", "только", "сеть", "сети", "когда", "или", "ещ\u{0451}"];

fn cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

/// The words of `s` (letters only), lowercase.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Why `uk` is not natural Ukrainian, if it is not.
fn not_ukrainian(uk: &str) -> Option<String> {
    if let Some(c) = uk.chars().find(|c| RUSSIAN_LETTERS.contains(c)) {
        return Some(format!("the Russian letter {c}"));
    }
    words(uk).into_iter().find(|w| RUSSIAN_WORDS.contains(&w.as_str())).map(|w| format!("the Russian word {w:?}"))
}

fn unique(mut slots: Vec<&str>) -> Vec<&str> {
    slots.dedup();
    slots
}

#[test]
fn every_text_has_ukrainian_words_with_the_same_slots() {
    let texts: Vec<&Text> = all().collect();
    assert!(texts.len() > 150, "the tables hold every text of check: {}", texts.len());
    for t in &texts {
        assert!(!t.en.trim().is_empty() && !t.uk.trim().is_empty(), "{}: no words", t.code);
        assert_eq!(unique(slots(t.en)), unique(slots(t.uk)), "{}: other slots in the Ukrainian words", t.code);
        if t.same {
            assert_eq!(t.en, t.uk, "{}", t.code);
        } else {
            assert!(cyrillic(t.uk), "{}: no Ukrainian words: {:?}", t.code, t.uk);
            assert_ne!(t.en, t.uk, "{}", t.code);
        }
        assert_eq!(not_ukrainian(t.uk), None, "{}: {:?}", t.code, t.uk);
    }
    for (i, t) in texts.iter().enumerate() {
        assert!(!texts[..i].iter().any(|o| o.code == t.code), "{}: two texts with one code", t.code);
    }
}

/// A text renders in both languages with each slot filled, and nothing else changes.
#[test]
fn a_phrase_fills_its_slots_in_each_language() {
    for t in all() {
        let mut p = t.p();
        for (n, key) in unique(slots(t.en)).into_iter().enumerate() {
            p = p.arg(leak(key), format!("<{n}>"));
        }
        for lang in [Lang::En, Lang::Uk] {
            let got = p.render(lang);
            assert!(!slots(&got).iter().any(|k| slots(t.en).contains(k)), "{} {lang:?}: a slot is left: {got}", t.code);
        }
    }
    let netplan = wifi::NOT_JOINED_FIX.arg("iface", "wlan9").render(Lang::Uk);
    assert!(netplan.contains("`wifis: { wlan9: { dhcp4: true, access-points: {"), "{netplan}");
    let nested = host::ROUTES_DETAIL.arg("list", "eth0=100, wlo1=100").sub("primary", host::ROUTES_PRIMARY.arg("iface", "usb0"));
    assert_eq!(nested.render(Lang::En), "metrics eth0=100, wlo1=100; primary usb0 is not monitored");
    assert_eq!(nested.render(Lang::Uk), "метрики eth0=100, wlo1=100; основний usb0 не відстежується");
}

fn leak(key: &str) -> &'static str {
    Box::leak(key.to_string().into_boxed_str())
}

/// Each readiness rule of `lw_config::RULES` has Ukrainian words, and the table has no other code.
#[test]
fn every_readiness_rule_has_ukrainian_words() {
    for r in lw_config::RULES {
        let uk = rules::UK.iter().filter(|w| w.code == r.code).collect::<Vec<_>>();
        assert_eq!(uk.len(), 1, "{}: one row of Ukrainian words", r.code);
        let w = uk[0];
        assert!(cyrillic(w.spoils) && !w.threshold.trim().is_empty(), "{}", r.code);
        assert_eq!((not_ukrainian(w.spoils), not_ukrainian(w.threshold)), (None, None), "{}", r.code);
        assert_eq!(rules::words(r.code, (r.spoils, r.threshold), Lang::En), (r.spoils, r.threshold));
        assert_eq!(rules::words(r.code, (r.spoils, r.threshold), Lang::Uk), (w.spoils, w.threshold));
    }
    for w in rules::UK {
        assert!(lw_config::RULES.iter().any(|r| r.code == w.code), "{}: no such rule", w.code);
    }
}

/// The test above can fail: a Russian text and a missing slot are found.
#[test]
fn the_checks_of_the_words_find_a_fault() {
    assert_eq!(not_ukrainian("немає відповіді"), None);
    assert!(not_ukrainian("нет ответа").is_some());
    assert!(not_ukrainian("под\u{044A}езд").is_some());
    assert_ne!(unique(slots("from {path}")), unique(slots("з {шлях}")));
    assert!(!cyrillic("from {path}"));
}
