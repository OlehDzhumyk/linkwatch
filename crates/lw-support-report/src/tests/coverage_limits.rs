//! The limits of docs/LIMITS.md that the support pack shows, EN and UK (task 0313). Synthetic
//! data only.

use super::*;

const ONE_PATH: [(SupportLang, &str); 2] =
    [(SupportLang::En, "Only one path was measured"), (SupportLang::Uk, "Вимірювали лише один шлях")];
const LONG: [(SupportLang, &str); 2] =
    [(SupportLang::En, "This session is longer than 30 days"), (SupportLang::Uk, "Сеанс триває понад 30 днів")];

/// Whether every format of every audience has the sentence; a format that differs from the
/// others fails the test.
fn shows(sv: &SessionResult, (lang, needle): (SupportLang, &str)) -> bool {
    let input = SupportInput { sessions: std::slice::from_ref(sv), site: None, router_audit: None, cve: None, router_log: &[] };
    let mut seen = Vec::new();
    for audience in AUDIENCES {
        let p = build_pack(&input, &SupportOpts { audience, lang, ..Default::default() });
        for out in [p.short_text.clone(), render_markdown(&p), render_html(&p), serde_json::to_string(&p).unwrap()] {
            seen.push(out.contains(needle));
        }
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{lang:?} {needle:?}: {seen:?}");
    seen[0]
}

#[test]
fn the_pack_shows_only_the_limits_that_apply() {
    let wifi = || mk_iface("wlo1", IfaceRole::Wifi, 100.0, 0, Some(-50.0), None);
    let cable = || mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None);
    let one_second = 1.0 / 3600.0;
    // (name, paths, hours, one-path line, long-session line)
    let rows = [
        ("one path", vec![wifi()], 8.0, true, false),
        ("two paths", vec![wifi(), cable()], 8.0, false, false),
        ("no path", vec![], 0.0, false, false),
        ("exactly 30 days", vec![wifi(), cable()], 720.0, false, false),
        ("30 days and 1 s", vec![wifi(), cable()], 720.0 + one_second, false, true),
    ];
    for (name, ifaces, hours, one_path, long) in rows {
        let sv = mk_session("l1", "kitchen", None, hours, ifaces, vec![]);
        for needle in ONE_PATH {
            assert_eq!(shows(&sv, needle), one_path, "{name}: {needle:?}");
        }
        for needle in LONG {
            assert_eq!(shows(&sv, needle), long, "{name}: {needle:?}");
        }
    }
}
