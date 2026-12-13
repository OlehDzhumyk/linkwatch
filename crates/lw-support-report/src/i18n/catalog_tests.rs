use super::*;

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

/// Task 0263 item 7: the Ukrainian sentence of a headline code in the pack is the `vc.<code>` text
/// of the page, for every code whose page text is a plain template (the clause codes have their own
/// rows below). A code that drifts on either side fails here, not in a table that calls the pack
/// function on both sides.
#[test]
fn a_plain_headline_code_has_the_same_ukrainian_text_in_the_pack_and_on_the_page() {
    let (mut checked, mut drift) = (Vec::new(), Vec::new());
    for code in crate::verdict::CODES {
        let Some(page) = uk(&format!("vc.{code}")) else { continue };
        // `live_host_stalled` is a live sentence: a pack has no live verdict, and its Rust text (the
        // outage alert) words the same fact differently from the page (follow-up of task 0263).
        if page.contains("_clause}") || *code == "live_host_stalled" {
            continue;
        }
        let args: std::collections::BTreeMap<String, String> =
            placeholders(page).into_iter().map(|k| (k.to_string(), "7".to_string())).collect();
        let want = fill(page, |k| args.get(k).cloned()).unwrap();
        let h = crate::verdict::Headline { verdict: None, code, args, text: "english".into() };
        let got = crate::i18n::headline_text(SupportLang::Uk, &h);
        if got != want {
            drift.push(format!("{code}:\n  pack {got}\n  page {want}"));
        }
        checked.push(*code);
    }
    assert!(drift.is_empty(), "{}", drift.join("\n"));
    for must in ["other_network", "dhcp_server_changed", "router_resets", "all_ok_observer", "all_ok_load", "wifi_weak"] {
        assert!(checked.contains(&must), "{must} was not compared: {checked:?}");
    }
}

#[test]
fn the_one_path_health_says_the_same_in_the_pack_and_on_the_page() {
    // Task 0249: the inconclusive clause is there only when the count is not 0, as the page fills
    // `{inconclusive_clause}` from `report.single_inconclusive`.
    for (code, extra) in
        [("single_health", None), ("single_health_no_link", Some(("cable", "eth1"))), ("single_health_no_wifi", Some(("wifi", "wlo1")))]
    {
        for inc in ["0", "2"] {
            let mut args: std::collections::BTreeMap<String, String> =
                [("iface", "eth0"), ("pct", "99.992"), ("inconclusive", inc), ("longest", "3"), ("n", "7")]
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .into();
            if let Some((k, v)) = extra {
                args.insert(k.into(), v.into());
            }
            let clause =
                if inc == "0" { String::new() } else { fill(uk("report.single_inconclusive").unwrap(), |_| Some(inc.into())).unwrap() };
            let page = fill(uk(&format!("vc.{code}")).unwrap(), |k| {
                if k == "inconclusive_clause" { Some(clause.clone()) } else { args.get(k).cloned() }
            })
            .unwrap();
            let h = crate::verdict::Headline { verdict: None, code, args: args.clone(), text: "english".into() };
            let pack = crate::i18n::headline_text(SupportLang::Uk, &h);
            assert_eq!(pack, page, "{code}, {inc} inconclusive");
            assert_eq!(pack.contains("не вдалося віднести до причини"), inc != "0", "{pack}");
        }
    }
}

#[test]
fn the_clean_one_path_advice_says_the_same_in_the_pack_and_on_the_page() {
    // Task 0294: the page fills `{advice_clause}` from `report.single_advice_*` by the `advice`
    // arg, as `report.ts` does; a path that is not Wi-Fi gets no cable advice on either surface.
    let en = parse(include_str!("../../../../src/web/ui/src/locale_en.ts"));
    for code in ["single_clean", "single_load"] {
        for (advice, key) in [("cable", "report.single_advice_cable"), ("second_path", "report.single_advice_second")] {
            let args: std::collections::BTreeMap<String, String> =
                [("n", "3"), ("advice", advice)].map(|(k, v)| (k.to_string(), v.to_string())).into();
            let page = |vc: &str, clause: &str| {
                fill(vc, |k| if k == "advice_clause" { Some(clause.to_string()) } else { args.get(k).cloned() }).unwrap()
            };
            let vc = format!("vc.{code}");
            let page_uk = page(uk(&vc).unwrap(), uk(key).unwrap_or(""));
            let page_en = page(&en[vc.as_str()], en.get(key).map_or("", String::as_str));
            let h = crate::verdict::Headline { verdict: None, code, args: args.clone(), text: "english".into() };
            assert_eq!(crate::i18n::headline_text(SupportLang::Uk, &h), page_uk, "{code}, {advice}");
            let cable = page_uk.contains("кабель") || page_en.contains("cable") || page_en.contains("Ethernet");
            assert_eq!(cable, advice == "cable", "{code}, {advice}: {page_en} / {page_uk}");
        }
    }
}

#[test]
fn a_layer_of_one_path_has_one_text_in_rust_and_on_the_page() {
    // Task 0300 (ADR 0010): the English sentence is the same in Rust and in `locale_en.ts`, and
    // ends with the caveat; the pack has the Ukrainian text of the page.
    use crate::model::Verdict;
    let en = parse(include_str!("../../../../src/web/ui/src/locale_en.ts"));
    for v in [Verdict::LineProblem, Verdict::InternetProblem, Verdict::UpstreamProblem, Verdict::Dns] {
        // A live verdict in which one path takes part.
        let h = crate::verdict::headline(&crate::analyze::Report::default(), Some(crate::verdict::LiveVerdict::new(v, true)));
        let key = format!("vc.{}", h.code);
        assert!(h.code.starts_with("single_"), "{v:?}: {}", h.code);
        assert!(h.text.ends_with(crate::verdict::ROUTER_NOT_EXCLUDED), "{}", h.text);
        assert_eq!(en.get(key.as_str()), Some(&h.text), "{key}");
        assert_eq!(Some(crate::i18n::headline_text(SupportLang::Uk, &h).as_str()), uk(&key), "{key}");
    }
    // The live sentence of the page adds the same caveat (`now.ts`).
    assert_eq!(en.get("hero.one_path").map(String::as_str), Some(crate::verdict::ROUTER_NOT_EXCLUDED));
    assert_eq!(uk("hero.one_path"), Some(crate::i18n::ROUTER_NOT_EXCLUDED_UK));
    assert!(uk("vc.single_line").unwrap().ends_with(crate::i18n::ROUTER_NOT_EXCLUDED_UK));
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
