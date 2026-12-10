//! Task 0364: a failing live verdict with the host-stall mark gets the stall sentence, not the
//! sentence of its layer. `Headline::verdict` stays the layer (the hero compares it).

use super::*;

/// A live verdict with the stall mark.
fn stalled(verdict: Verdict, one_path: bool) -> Option<LiveVerdict> {
    Some(LiveVerdict { host_stalled: true, ..LiveVerdict::new(verdict, one_path) })
}

fn two_paths() -> Report {
    report(vec![iface(IfaceRole::Wifi, None), iface(IfaceRole::Ethernet, None)], vec![], 0, 0)
}

#[test]
fn a_failing_live_verdict_with_the_mark_names_the_host_not_the_layer() {
    let text = "The measuring host stalled; its probes can have timed out on the host. The paths show router_problem, not confirmed as a network fault.";
    let h = headline(&two_paths(), stalled(Verdict::RouterProblem, false));
    check(&h, "live_host_stalled", &[("layer", "router_problem")], text);
    assert_eq!(h.verdict, Some(Verdict::RouterProblem));
    // Every failing layer, of two paths and of one: the stall sentence wins over the one-path
    // sentence (H5: no router caveat).
    for v in Verdict::ALL.into_iter().filter(|v| v.names_failure()) {
        for one_path in [false, true] {
            let h = headline(&two_paths(), stalled(v, one_path));
            assert_eq!((h.code, h.verdict), ("live_host_stalled", Some(v)), "{v:?}, one path {one_path}");
            assert_eq!(h.args.get("layer").map(String::as_str), Some(v.as_str()));
        }
    }
}

#[test]
fn without_the_mark_or_with_a_good_verdict_the_sentence_is_the_usual_one() {
    assert_eq!(headline(&two_paths(), live(Verdict::RouterProblem)).code, "router");
    assert_eq!(headline(&two_paths(), live_one(Verdict::UpstreamProblem)).code, "single_upstream");
    // Q3: `AllOk` with the mark still set has no caveat.
    assert_eq!(headline(&two_paths(), stalled(Verdict::AllOk, false)).code, "all_ok_clean");
    // `Unknown` is no live verdict (rule 1): the report decides.
    assert_eq!(headline(&two_paths(), stalled(Verdict::Unknown, false)), headline(&two_paths(), None));
}

/// Evidence that does not come from the late probes keeps its place before the stall sentence.
#[test]
fn other_network_evidence_comes_before_the_stall_sentence() {
    let c = Counts { evidence: Evidence { other_network: true, ..Default::default() }, ..basis(&two_paths()).counts };
    let c = Counts { one_path: OnePath { live: stalled(Verdict::RouterProblem, false), ..c.one_path.clone() }, ..c };
    assert_eq!(explain_with(Some(Verdict::RouterProblem), &c).code, "other_network");
}

/// Task 0437 item 4: the Ukrainian stall sentence names the layer in words, as the English one
/// names it, never by its code (`router_problem`).
#[test]
fn the_ukrainian_stall_sentence_names_the_layer_in_words() {
    use crate::verdict::text::{Lang, localized};
    for v in Verdict::ALL.into_iter().filter(|v| v.names_failure()) {
        let uk = localized(Lang::Uk, &headline(&two_paths(), stalled(v, false)));
        assert!(uk.starts_with("Вимірювальний пристрій гальмував"), "{v:?}: {uk}");
        assert!(!uk.contains(v.as_str()) && !uk.contains('_'), "{v:?}: a code in the sentence: {uk}");
    }
    let uk = localized(Lang::Uk, &headline(&two_paths(), stalled(Verdict::RouterProblem, false)));
    assert!(uk.contains("«проблема роутера»"), "{uk}");
}
