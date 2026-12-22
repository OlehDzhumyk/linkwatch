//! Task 0295: the Ukrainian headline is the page text (`locale_uk.ts`) filled with the arguments.

use super::*;
use crate::verdict::text::{Lang, localized};

fn uk(code: &'static str, args: &[(&str, &str)]) -> String {
    let args = args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    localized(Lang::Uk, &Headline { verdict: None, code, args, text: "english".into() })
}

#[test]
fn every_headline_code_has_a_ukrainian_text() {
    for code in CODES {
        let every = ["n", "iface", "pct", "dbm", "longest", "cable", "wifi", "layer"].map(|k| (k, "7"));
        let text = uk(code, &every);
        assert!(text != "english" && !text.is_empty() && !text.contains('{'), "{code}: {text}");
    }
}

/// The clauses that a rule adds by an argument: the inconclusive incidents, the advice, the end of
/// an evidence sentence.
#[test]
fn the_arguments_of_a_headline_select_its_clauses() {
    let health = [("iface", "eth0"), ("pct", "98.900"), ("longest", "3"), ("n", "1")];
    let start = "Єдиний виміряний шлях eth0 працював 98.900% часу (враховано простої з усіх причин, крім пристрою-спостерігача";
    let end = "); найдовший обрив з вини мережі 3 с (інцидентів: 1). Додайте другий шлях, щоб відрізнити Wi-Fi від лінії.";
    assert_eq!(uk("single_health", &health), format!("{start}{end}"));
    let with_two = [&health[..], &[("inconclusive", "2")]].concat();
    assert_eq!(uk("single_health", &with_two), format!("{start}, зокрема інцидентів, які не вдалося віднести до причини: 2{end}"));
    let clean = "Вимірюється один шлях, і він чистий.";
    assert_eq!(uk("single_clean", &[("advice", "cable")]), format!("{clean} Додайте кабель, щоб відрізнити Wi-Fi від лінії."));
    assert_eq!(
        uk("single_clean", &[("advice", "second_path")]),
        format!("{clean} Додайте другий шлях, щоб відрізнити несправність цього шляху від лінії.")
    );
    assert!(uk("other_network", &[]).ends_with("спільного звернення."));
    assert!(uk("other_network", &[("every_point_busy", "1")]).ends_with("звернення. Усі точки вимірювання були перевантажені."));
}

#[test]
fn a_missing_argument_keeps_the_english_text() {
    assert_eq!(uk("wifi_weak", &[]), "english");
}
