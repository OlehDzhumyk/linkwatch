//! docs/FAILURE-SCENARIOS.md E6: an interface is renamed, or a USB adapter is re-plugged. Which
//! row covers what:
//! - Re-plug, same name, link side: the tick reads `present = false` while the adapter is out,
//!   and reads it present again by name. One `link_change` each way, in the same path.
//!   (`fs_e06_a_path_whose_adapter_is_out_reads_not_present_and_recovers_by_name`)
//! - Rename, or an adapter that comes under a new name, path side: the new name is a new path
//!   (hot add, task 0434); the old name stays a path and reads `present = false`.
//!   (`fs_e06_a_new_name_is_a_new_path_and_a_known_name_is_not`)
//! - Not covered: a real interface that goes away and returns. `link::read` reads the real
//!   `/sys/class/net`, so that needs a network namespace (out of scope of task 0152).

use super::super::{DnsPlan, TickPlan, probe_all};
use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::hot_add::{IfaceList, rescan};

/// An interface name that the test host does not have.
const GONE: &str = "lwe6gone0";

fn no_targets() -> Config {
    let mut cfg = Config::default();
    cfg.targets.internet = Vec::new();
    cfg.targets.tcp = Vec::new();
    cfg
}

/// One tick of the probe loop, with no probe to send.
async fn tick(ctx: &Ctx, track: &mut LinkTrack) -> Vec<super::super::Probed> {
    let plan = TickPlan { isp: None, do_tcp: false, timeout: Duration::from_millis(100), dns6_round: None };
    probe_all(ctx, &lw_sense::probe::v6::Kernel, &ctx.ifaces.get(), track, plan, DnsPlan { round: None, routers: &Default::default() })
        .await
}

/// The `link_change` events as (interface, present before, present after).
fn presence(events: &[EventKind]) -> Vec<(&str, bool, bool)> {
    events
        .iter()
        .map(|ev| match ev {
            EventKind::LinkChange { iface, from, to } => (iface.as_str(), from.present, to.present),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[tokio::test]
async fn fs_e06_a_path_whose_adapter_is_out_reads_not_present_and_recovers_by_name() {
    let present = |name: &str| link::read(name).expect("a read link").present;
    assert!(!present(GONE) && present("lo"), "the test host needs its loopback and no {GONE}");
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["lo", GONE], no_targets()).await;
    let mut feed = ctx.live.feed.subscribe();
    let mut track = LinkTrack::default();
    // The tick before: `lo` was out (its adapter unplugged), `GONE` was there with an address.
    let out = LinkState::default();
    let there =
        LinkState { present: true, up: true, carrier: true, ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)), prefix_len: Some(24), ..out.clone() };
    track.links.insert("lo".into(), out);
    track.links.insert(GONE.into(), there);

    let samples = tick(&ctx, &mut track).await;
    // Both paths stay in the run, in the same order, under the same names.
    let seen: Vec<_> = samples.iter().map(|p| (p.s.iface.as_str(), p.s.link.as_ref().map(|l| l.present))).collect();
    assert_eq!(seen, [("lo", Some(true)), (GONE, Some(false))]);
    assert_eq!(ctx.ifaces.get().len(), 2, "no path was added or dropped");
    let events = events_so_far(&ctx, &mut feed).await;
    assert_eq!(presence(&events), [("lo", false, true), (GONE, true, false)]);

    // The next tick: nothing changed, so no second event.
    tick(&ctx, &mut track).await;
    assert_eq!(events_so_far(&ctx, &mut feed).await.len(), 0);
}

/// A physical interface under the fake sysfs `root`: a `device` link and ARPHRD_ETHER.
fn plug(root: &std::path::Path, name: &str) {
    std::fs::create_dir_all(root.join(name).join("device")).unwrap();
    std::fs::write(root.join(name).join("type"), "1\n").unwrap();
}

#[test]
fn fs_e06_a_new_name_is_a_new_path_and_a_known_name_is_not() {
    let sys = tempfile::tempdir().unwrap();
    plug(sys.path(), "eth7");
    let list = IfaceList::new(vec![("eth7".into(), IfaceRole::Ethernet)]);
    let mut changes = Vec::new();
    let mut scan = |list: &IfaceList| rescan(sys.path(), list, &mut |ev| changes.push(ev));

    // Re-plug under the same name: it is the path of the run already.
    scan(&list);
    // Renamed by udev (`eth7` -> `enx0`): the new name is a new path, the old one stays.
    std::fs::remove_dir_all(sys.path().join("eth7")).unwrap();
    plug(sys.path(), "enx0");
    scan(&list);
    let names: Vec<_> = list.get().iter().map(|(n, _)| n.clone()).collect();
    assert_eq!(names, ["eth7", "enx0"]);
    assert_eq!(
        presence(&changes),
        [("enx0", false, link::read("enx0").expect("a read link").present)],
        "one link_change, for the new name only"
    );
}
