//! Task 0373 f5 (wave 12 review, Opus r1 of 0352, f5): a Ukrainian ask with a count uses the
//! plural form of that count (1, 21: one; 2..4, 22: few; 5..20, 11..14: many). English stays.

use super::*;
use i18n::*;

const UK: SupportLang = SupportLang::Uk;

#[test]
fn a_ukrainian_ask_with_a_count_uses_the_plural_form_of_that_count() {
    // The text, a part it must contain.
    let rows: Vec<(String, &str)> = vec![
        (ask_dns_rat(UK, 1), "Зафіксовано 1 збій DNS"),
        (ask_dns_rat(UK, 3), "Зафіксовано 3 збої DNS"),
        (ask_dns_rat(UK, 5), "Зафіксовано 5 збоїв DNS"),
        (ask_dns_rat(UK, 11), "Зафіксовано 11 збоїв DNS"),
        (ask_dns_rat(UK, 21), "Зафіксовано 21 збій DNS"),
        (ask_dns_rat(UK, 22), "Зафіксовано 22 збої DNS"),
        (ask_isp_line_rat(UK, 1, 0, false, OutagePaths::Every), "Зафіксовано 1 неспровокований збій за роутером"),
        (ask_isp_line_rat(UK, 3, 0, true, OutagePaths::Every), "Зафіксовано 3 неспровоковані збої за роутером"),
        (ask_isp_line_rat(UK, 3, 0, false, OutagePaths::One), "Зафіксовано 3 неспровоковані збої за роутером"),
        (ask_isp_line_rat(UK, 12, 0, true, OutagePaths::Partly), "Зафіксовано 12 неспровокованих збоїв за роутером"),
        (ask_isp_line_rat(UK, 3, 1, false, OutagePaths::Every), "лише 1 збою, під час якого вузол провайдера не відповідав"),
        (ask_isp_line_rat(UK, 5, 3, false, OutagePaths::Every), "лише 3 збоїв, під час яких вузол провайдера не відповідав"),
        (ask_router_rat(UK, 3, 1, true), "(3 рази) або перезавантажувався (1 раз)"),
        (ask_router_rat(UK, 1, 5, false), "(1 раз) і зафіксував 5 перезавантажень WAN"),
        (ask_router_rat(UK, 2, 2, false), "(2 рази) і зафіксував 2 перезавантаження WAN"),
        (ask_bufferbloat_rat(UK, Some(300.0), Some(20.0), 1), "1 короткий збій лише"),
        (ask_bufferbloat_rat(UK, Some(300.0), Some(20.0), 3), "3 короткі збої лише"),
        (ask_sec_hardening_rat(UK, &[], 3, 0), "3 відомі CVE"),
        (ask_sec_hardening_rat(UK, &[], 1, 0), "1 відому CVE"),
        (ask_landlord_poe_rat(UK, Some(1), Some(6.0)), "до 1 стіни"),
        (ask_landlord_poe_rat(UK, Some(3), Some(18.0)), "до 3 стін"),
    ];
    let fails: Vec<String> = rows.iter().filter(|(t, want)| !t.contains(want)).map(|(t, want)| format!("want {want:?} in {t:?}")).collect();
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

#[test]
fn the_english_asks_with_a_count_do_not_change() {
    let en = SupportLang::En;
    assert_eq!(
        ask_dns_rat(en, 3),
        "3 incident(s) failed DNS name resolution while direct IPv4/TCP probes to external targets kept answering."
    );
    assert_eq!(ask_router_rat(en, 1, 2, false), "Router failed to answer on LAN 1 time(s) and recorded 2 WAN uptime reset(s).");
    assert!(ask_isp_line_rat(en, 3, 1, false, OutagePaths::Every).contains("3 unprovoked outage(s) beyond the router"));
}
