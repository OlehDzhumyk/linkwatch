use super::*;
use lw_core::locale::parse;

/// The message codes that can reach the pack: findings, patterns, observer notes, incident
/// context, comparison, clock warnings, session limits and network match reasons.
const PACK_PREFIXES: [&str; 8] = ["f_", "pt_", "o_", "c_", "cf_", "cw_", "sb_", "n_"];

fn placeholders(s: &str) -> std::collections::BTreeSet<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(name, _)| name)).collect()
}

#[test]
fn no_pack_message_code_falls_back_to_english() {
    let en = parse(include_str!("../../../../src/web/ui/src/locale_en.ts"));
    let codes: Vec<&str> =
        en.keys().filter_map(|k| k.strip_prefix("m.")).filter(|c| PACK_PREFIXES.iter().any(|p| c.starts_with(p))).collect();
    assert!(codes.len() >= 80, "the English catalog was not read: {codes:?}");
    let missing: Vec<&&str> = codes.iter().filter(|c| uk(&format!("m.{c}")).is_none()).collect();
    assert!(missing.is_empty(), "no Ukrainian text: {missing:?}");
    for c in codes {
        let key = format!("m.{c}");
        assert!(placeholders(uk(&key).unwrap()).is_subset(&placeholders(&en[key.as_str()])), "unknown argument in {key}");
    }
}

/// Task 0219 r3 f2: every host alert kind has a Ukrainian name in the incident context note
/// (`c_host`); the pack never shows a raw code such as `ac_power_lost`.
#[test]
fn every_host_alert_kind_has_a_ukrainian_name_in_the_context_note() {
    use lw_model::HostAlertKind::*;
    let rows = [
        (HighCpu, "високе навантаження процесора"),
        (LowMemory, "мало пам'яті"),
        (DriverReset, "скидання драйвера"),
        (DriverResetSoft, "м'яке скидання драйвера (слабка ознака)"),
        (WifiPowerSave, "енергозбереження Wi-Fi"),
        (Undervoltage, "низька напруга"),
        (ThermalThrottle, "тепловий троттлінг"),
        (ClockUnsynced, "годинник не синхронізовано"),
        (AcPowerLost, "перехід на живлення від батареї"),
        (AcPowerBack, "повернення живлення від мережі"),
        (VpnUp, "VPN-тунель увімкнено"),
        (VpnDown, "VPN-тунель вимкнено"),
        (Other, "інше"),
    ];
    for (kind, name) in rows {
        let m = lw_model::msg!("c_host", "{at} host alert ({alert}): {detail}", at = "10:00:00", alert = kind.as_str(), detail = "d");
        let text = message(SupportLang::Uk, &m);
        assert!(text.contains(&format!("({name})")), "{}: {text}", kind.as_str());
    }
}

#[test]
fn an_unknown_code_or_a_missing_argument_keeps_the_english_text() {
    let unknown = lw_model::msg!("f_not_there", "English {n}", n = 1);
    assert_eq!(message(SupportLang::Uk, &unknown), "English 1");
    let mut short = lw_model::msg!("f_stalls", "{n} stalls", n = 2);
    short.args.clear();
    assert_eq!(message(SupportLang::Uk, &short), "2 stalls");
}

#[test]
fn a_layer_of_one_path_has_one_text_in_rust_and_on_the_page() {
    // Task 0300 (ADR 0010): the English sentence is the same in Rust and in `locale_en.ts`, and
    // ends with the caveat.
    use crate::model::Verdict;
    let en = parse(include_str!("../../../../src/web/ui/src/locale_en.ts"));
    for v in [Verdict::LineProblem, Verdict::InternetProblem, Verdict::UpstreamProblem, Verdict::Dns] {
        // A live verdict in which one path takes part.
        let h = crate::verdict::headline(&crate::analyze::Report::default(), Some(crate::verdict::LiveVerdict::new(v, true)));
        let key = format!("vc.{}", h.code);
        assert!(h.code.starts_with("single_"), "{v:?}: {}", h.code);
        assert!(h.text.ends_with(crate::verdict::ROUTER_NOT_EXCLUDED), "{}", h.text);
        assert_eq!(en.get(key.as_str()), Some(&h.text), "{key}");
    }
    // The layer that a part of the paths proves, and no proof at all (ADR 0027): the same texts.
    for (v, part_proven) in
        [(Verdict::LineProblem, true), (Verdict::InternetProblem, true), (Verdict::UpstreamProblem, true), (Verdict::RouterOrBeyond, false)]
    {
        let live = crate::verdict::LiveVerdict { part_proven, ..crate::verdict::LiveVerdict::new(v, false) };
        let h = crate::verdict::headline(&crate::analyze::Report::default(), Some(live));
        assert_eq!(h.code.ends_with("_part"), part_proven, "{v:?}: {}", h.code);
        assert_eq!(en.get(format!("vc.{}", h.code).as_str()), Some(&h.text), "{}", h.code);
    }
    // The live sentence of the page adds the same caveat (`now.ts`), and the pack reads it.
    assert_eq!(en.get("hero.one_path").map(String::as_str), Some(crate::verdict::ROUTER_NOT_EXCLUDED));
    assert!(uk("vc.single_line").unwrap().ends_with(crate::i18n::router_not_excluded(SupportLang::Uk)));
}

#[test]
fn the_page_compares_the_router_caveat_by_every_layer_code_of_one_path() {
    // Architecture review 2, should 5: `now.ts` keeps a list of the headline codes of a layer
    // that one path proves (`LAYER_CODES`); `single_<code>` is the same layer with the router
    // caveat. The list must equal what the headline gives, or the page shows two stories.
    use crate::model::Verdict;
    let now = include_str!("../../../../src/web/ui/src/now.ts");
    let list = now.split_once("const LAYER_CODES = [").and_then(|(_, r)| r.split_once(']')).expect("LAYER_CODES in now.ts").0;
    let page: std::collections::BTreeSet<&str> = list.split(',').map(|c| c.trim().trim_matches('"')).filter(|c| !c.is_empty()).collect();
    let live = |verdict, one_path| {
        crate::verdict::headline(&crate::analyze::Report::default(), Some(crate::verdict::LiveVerdict::new(verdict, one_path)))
    };
    let mut rust = std::collections::BTreeSet::new();
    for v in Verdict::ALL {
        let h = live(v, true);
        let caveat = h.text.ends_with(crate::verdict::ROUTER_NOT_EXCLUDED);
        // Every layer that one path can prove gets the caveat, and no other verdict does
        // (second-family review of task 0323).
        assert_eq!(caveat, v.provable_by_one_path(), "{v:?}: {}", h.text);
        if !caveat {
            continue;
        }
        let code = h.code.strip_prefix("single_").unwrap_or_else(|| panic!("{v:?}: {} has no single_ prefix", h.code));
        assert_eq!(live(v, false).code, code, "{v:?}: the code without the caveat");
        rust.insert(code);
    }
    assert!(!rust.is_empty(), "no one-path layer headline");
    assert_eq!(page, rust);
}
