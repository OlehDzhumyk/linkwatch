use super::*;

/// The message codes that can reach the pack: findings, patterns, observer notes, incident
/// context, comparison, clock warnings, session limits and network match reasons.
const PACK_PREFIXES: [&str; 8] = ["f_", "pt_", "o_", "c_", "cf_", "cw_", "sb_", "n_"];

fn placeholders(s: &str) -> std::collections::BTreeSet<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(name, _)| name)).collect()
}

#[test]
fn no_pack_message_code_falls_back_to_english() {
    let en = parse(include_str!("../../web/ui/src/locale_en.ts"));
    let codes: Vec<&str> = en
        .keys()
        .filter_map(|k| k.strip_prefix("m."))
        .filter(|c| PACK_PREFIXES.iter().any(|p| c.starts_with(p)))
        .collect();
    assert!(codes.len() >= 80, "the English catalog was not read: {codes:?}");
    let missing: Vec<&&str> = codes.iter().filter(|c| uk(&format!("m.{c}")).is_none()).collect();
    assert!(missing.is_empty(), "no Ukrainian text: {missing:?}");
    for c in codes {
        let key = format!("m.{c}");
        assert!(placeholders(uk(&key).unwrap()).is_subset(&placeholders(&en[key.as_str()])), "unknown argument in {key}");
    }
}

#[test]
fn an_unknown_code_or_a_missing_argument_keeps_the_english_text() {
    let unknown = crate::msg!("f_not_there", "English {n}", n = 1);
    assert_eq!(message(SupportLang::Uk, &unknown), "English 1");
    let mut short = crate::msg!("f_stalls", "{n} stalls", n = 2);
    short.args.clear();
    assert_eq!(message(SupportLang::Uk, &short), "2 stalls");
}
