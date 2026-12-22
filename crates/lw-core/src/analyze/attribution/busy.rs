//! The busy Wi-Fi channel as a cause and as a blind of one incident (ADR 0025): the one place that
//! says when the channel around an outage was too busy, for `network` (the cause) and `blinding`.
//! `analyze::busy` measures the channel.

use super::{Finding, IncidentFacts, Msg, limits};
use crate::analyze::busy::{BusyRaised, shown_pct};
use crate::model::IfaceRole;

/// What a busy channel says about one incident.
pub(super) struct BusyAir {
    /// `None`: a part of the load can be ours, so the channel is no cause.
    pub cause: Option<Msg>,
    pub blind: Msg,
}

/// The channel at the fixed limit: busy for any network, whatever is usual.
fn always_too_busy(pct: Option<f64>) -> Option<f64> {
    pct.filter(|b| *b >= limits::BUSY_CHANNEL_PCT)
}

/// The finding names the raised channel as a likely reason ([`of`]), not only a channel at the fixed
/// limit: that one is named beside each other cause too.
pub fn names_raised_channel(f: &Finding) -> bool {
    f.evidence.iter().any(|e| e.msg.code == "a_busy_raised")
}

/// The channel around an outage of a path was too busy to say what failed behind it.
pub fn is_busy_air(pct: Option<f64>, full: bool) -> bool {
    full || always_too_busy(pct).is_some()
}

/// The blind of a channel that was much busier than usual, when a part of the load can be ours.
fn own_part_blind(r: BusyRaised) -> Msg {
    crate::msg!(
        "b_busy_own",
        "The Wi-Fi channel was {pct}% busy ({usual}% is usual), and a part of the load can be this computer: this drop cannot show whether the router or the line failed.",
        pct = shown_pct(r.pct),
        usual = shown_pct(r.usual)
    )
}

/// A path that is not Wi-Fi failed in the same outage: the air cannot be the reason for both.
fn failed_without_radio(f: &IncidentFacts) -> bool {
    f.other_failed.iter().any(|o| o.role != IfaceRole::Wifi)
}

/// The busy channel of the incident: much busier than usual because of other senders, else at the
/// fixed limit, else much busier than usual with a part of our own load (a blind only). A raised
/// channel is no reason for an outage that is proven beyond the router (ADR 0010), or that a path
/// without radio had too.
pub(super) fn of(f: &IncidentFacts) -> Option<BusyAir> {
    if f.role != IfaceRole::Wifi {
        return None;
    }
    if let Some(r) = f.busy_raised.filter(|_| !f.beyond_router_proven && !failed_without_radio(f)) {
        let (pct, usual) = (shown_pct(r.pct), shown_pct(r.usual));
        return Some(BusyAir {
            cause: Some(crate::msg!(
                "a_busy_raised",
                "The Wi-Fi channel was much busier than usual: {pct}%, and {usual}% is usual. It is a likely reason.",
                pct = pct.clone(),
                usual = usual.clone()
            )),
            blind: crate::msg!(
                "b_busy_raised",
                "The Wi-Fi channel was {pct}% busy ({usual}% is usual): this drop cannot show whether the router or the line failed.",
                pct = pct,
                usual = usual
            ),
        });
    }
    let Some(pct) = always_too_busy(f.busy_pct).map(|b| format!("{b:.0}")) else {
        return f.air_full.map(|r| BusyAir { cause: None, blind: own_part_blind(r) });
    };
    Some(BusyAir {
        cause: Some(crate::msg!("a_busy_channel", "The Wi-Fi channel was {pct}% busy.", pct = pct.clone())),
        blind: crate::msg!(
            "b_busy_channel",
            "The Wi-Fi channel was {pct}% busy: this drop cannot show whether the router or the line failed.",
            pct = pct
        ),
    })
}
