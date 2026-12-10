//! C6 of docs/FAILURE-SCENARIOS.md: the ISP first hop changes (re-routing). The test gives
//! `take_isp_hop` the result of a discovery, as `isp_loop` does after its TTL walk. No probe is sent.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};

const OLD: Ipv4Addr = Ipv4Addr::new(198, 51, 100, 1);
const NEW: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 1);

/// What a person sees of one discovery: the note, and the ISP hop of the fingerprint event.
#[derive(Debug, PartialEq)]
enum Seen {
    Note(String),
    Fingerprint(Option<Ipv4Addr>),
}

/// One discovery: the hop it found, what the feed shows, and the hop of the run after it.
struct Row {
    case: &'static str,
    found: Option<Ipv4Addr>,
    want: Vec<Seen>,
    hop: Option<Ipv4Addr>,
}

#[tokio::test]
async fn fs_c06_a_new_isp_hop_gives_one_note_and_a_failed_discovery_keeps_the_old_hop() {
    let note = |hop, prev| Seen::Note(format!("isp hop {hop} (was {prev:?})"));
    let row = |case, found, want, hop| Row { case, found, want, hop };
    let rows = [
        row("first hop", Some(OLD), vec![note(OLD, None), Seen::Fingerprint(Some(OLD))], Some(OLD)),
        row("the same hop again", Some(OLD), vec![], Some(OLD)),
        row("discovery fails", None, vec![], Some(OLD)),
        row("a new hop", Some(NEW), vec![note(NEW, Some(OLD)), Seen::Fingerprint(Some(NEW))], Some(NEW)),
        row("discovery fails after the change", None, vec![], Some(NEW)),
    ];
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["lo"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    for Row { case, found, want, hop } in rows {
        take_isp_hop(&ctx, found);
        let got: Vec<_> = events_so_far(&ctx, &mut feed)
            .await
            .into_iter()
            .map(|ev| match ev {
                EventKind::Note { text } => Seen::Note(text),
                EventKind::NetworkInfo { fingerprint } => Seen::Fingerprint(fingerprint.isp_hop),
                other => panic!("{case}: {other:?}"),
            })
            .collect();
        assert_eq!(got, want, "{case}");
        assert_eq!(ctx.isp().addr(), hop, "{case}: the hop that the tick loop probes");
        // A new address must answer in the tick loop before it counts as known.
        assert!(!ctx.isp().known(), "{case}");
    }
}
