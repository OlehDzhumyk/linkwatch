//! Step 6 of `compare`: the plain-language findings.

use super::{CompareOpts, CompareReport, NetworkMatch, kind};
use crate::analyze::SessionResult;

/// Adds the network, overlap and tally findings to `rep`.
pub(super) fn say_findings(rep: &mut CompareReport, sessions: &[SessionResult], tally: kind::Tallies, opts: &CompareOpts) {
    say_network(rep, sessions.len());

    if rep.overlap_hours > 0.0 {
        let (h, tol) = (format!("{:.2}", rep.overlap_hours), format!("{:.1}", opts.tolerance_s));
        rep.say(crate::msg!(
            "cf_window",
            "Concurrent observation window (2+ points active at once): {h} h (clock tolerance ±{tol} s).",
            h = h,
            tol = tol
        ));
        if tally.shared > 0 {
            rep.say(crate::msg!(
                "cf_shared",
                "{n} shared outage(s) hit every active observer at the same time — router, cable line, or ISP problem.",
                n = tally.shared
            ));
        }
        if tally.wifi_only > 0 {
            rep.say(crate::msg!("cf_wifi_only", "{n} Wi-Fi-only outage(s) hit every Wi-Fi observer while a co-located wired connection stayed online — router Wi-Fi / AP problem, not the upstream line.", n = tally.wifi_only));
        }
        for (idx, count) in tally.local {
            rep.say(crate::msg!(
                "cf_local",
                "{label}: {n} local outage(s) happened while other active observer(s) stayed online — Wi-Fi issue at this point.",
                label = sessions[idx].label,
                n = count
            ));
        }
        for (band, count) in tally.band {
            rep.say(crate::msg!(
                "cf_band",
                "{band}: {n} band-specific outage(s) occurred while other frequency band(s) stayed online.",
                band = band,
                n = count
            ));
        }
    } else if sessions.len() >= 2 {
        rep.say(crate::msg!(
            "cf_no_overlap",
            "Sessions do not overlap in time — showing side-by-side comparison of rates and signal/speed."
        ));
    }
}

/// The finding about the networks of all `n` sessions, from the weakest pair
/// ([`CompareReport::weakest_match`]). "Confirmed" needs each pair to be `Same` (task 0700). A pair with
/// too few facts gives no finding.
fn say_network(rep: &mut CompareReport, n: usize) {
    let Some(weakest) = rep.weakest_match() else { return };
    let reason = weakest.reason.clone();
    let finding = match weakest.match_kind {
        NetworkMatch::Different => {
            let diffs = rep.network_matches.iter().filter(|m| m.match_kind == NetworkMatch::Different);
            let list: Vec<String> = diffs.map(|m| format!("{} vs {}: {}", m.a, m.b, m.reason)).collect();
            crate::msg!("cf_diff_net", "Warning: sessions may be from DIFFERENT networks ({list}).", list = list.join("; "))
        }
        NetworkMatch::Unknown => return,
        NetworkMatch::Likely => crate::msg!(
            "cf_likely_net",
            "All {n} sessions are probably from the same network, but the router MAC is not known in at least one of them ({reason}).",
            n = n,
            reason = reason
        ),
        NetworkMatch::Same => {
            crate::msg!("cf_same_net", "Network match confirmed across all {n} sessions ({reason}).", n = n, reason = reason)
        }
    };
    rep.say(finding);
}
