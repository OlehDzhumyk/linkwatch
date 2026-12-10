//! docs/FAILURE-SCENARIOS.md C5: the probe rate of each profile. The tick loop runs on the loopback
//! of the test host under the paused tokio clock, so one minute passes at once. The config has no
//! targets, so no probe is sent; the count of ticks is the rate of the probe rounds.

use super::*;
use crate::fs_network_facts::ctx_on;
use crate::session_choice::same_measurement;

/// The time of one run of the tick loop.
const MINUTE: Duration = Duration::from_secs(60);

/// A config of `profile` with no target, so a tick sends no packet.
fn quiet(profile: &str) -> Config {
    let mut cfg = Config::from_toml(&format!("profile = '{profile}'")).unwrap();
    cfg.targets.internet = Vec::new();
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = Vec::new();
    cfg.targets.isp_hop_auto = false;
    cfg
}

/// The ticks of the path `lo` (the count the live status shows) in one minute of the tick loop.
async fn ticks_in_a_minute(cfg: Config) -> u64 {
    let d = tempfile::tempdir().unwrap();
    let period = Duration::from_millis(cfg.intervals.probe_ms);
    let (ctx, stop) = ctx_on(d.path(), &["lo"], cfg).await;
    ctx.live
        .update(|s| s.ifaces.insert("lo".into(), IfaceLive { name: "lo".into(), role: Some(IfaceRole::Ethernet), ..Default::default() }));
    let run = tokio::spawn(tick_loop(ctx.clone(), Arc::new(Mutex::new(Summary::default()))));
    // Half a period short of the minute: the tick at the minute itself is not counted.
    tokio::time::sleep(MINUTE - period / 2).await;
    let ticks = ctx.live.read(|s| s.ifaces["lo"].ticks);
    stop.send(true).unwrap();
    run.await.unwrap().unwrap();
    ticks
}

#[tokio::test(start_paused = true)]
async fn fs_c05_each_profile_probes_at_its_own_rate() {
    // (profile, probe rounds per minute: light 5 s, standard 1 s, detailed 0.5 s)
    let rows = [("light", 12), ("standard", 60), ("detailed", 120)];
    for (profile, want) in rows {
        assert_eq!(ticks_in_a_minute(quiet(profile)).await, want, "{profile}");
    }
}

/// A profile change takes effect at the next start of the monitor. It opens a new session, so one
/// session never mixes two rates, and the new loop runs at the rate of the new profile.
#[tokio::test(start_paused = true)]
async fn fs_c05_a_profile_change_opens_a_new_session_at_the_new_rate() {
    let (before, after) = (quiet("standard"), quiet("light"));
    let json = |c: &Config| serde_json::to_value(c).unwrap();
    assert!(!same_measurement(&json(&before), &json(&after)), "a new profile must open a new session");
    assert!(same_measurement(&json(&before), &json(&quiet("standard"))), "the same profile continues the session");
    assert_eq!(ticks_in_a_minute(before).await, 60, "before the change");
    assert_eq!(ticks_in_a_minute(after).await, 12, "after the change");
}
