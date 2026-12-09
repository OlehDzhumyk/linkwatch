//! Task 0457 reject (2): a Wi-Fi path added during the run gets station and power-save samples
//! within one poll period, and the live row that the observer rules read (masking evidence).

use super::*;
use crate::fs_network_facts::ctx_on;
use crate::wifi_tasks::{WifiPoll, WifiRead};

/// A Wi-Fi radio of the test: every station read is associated, with power save on.
#[derive(Default)]
struct Radio {
    station_reads: Vec<String>,
}

impl WifiRead for Radio {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation> {
        self.station_reads.push(iface.into());
        Ok(WifiStation { iface: iface.into(), connected: true, power_save: Some(true), ..Default::default() })
    }
    fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn a_wifi_path_added_during_the_run_gets_station_and_power_save_within_one_poll_period() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    // A round every 1 s (the survey period), a station read every 4th round.
    (cfg.intervals.wifi_s, cfg.intervals.survey_s) = (4, 1);
    let (ctx, _stop) = ctx_on(d.path(), &["eth0"], cfg).await;
    let mut feed = ctx.live.feed.subscribe();
    let (mut poll, mut radio) = (WifiPoll::new(&ctx.cfg.intervals), Radio::default());
    poll.round(&ctx, &mut radio); // round 0, a station round: no Wi-Fi path yet
    assert!(radio.station_reads.is_empty());

    ctx.ifaces.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
    for _ in 0..4 {
        poll.round(&ctx, &mut radio); // one station period after the add
    }
    assert_eq!(radio.station_reads, ["wlx9"]);
    let live_ps = ctx.live.read(|s| s.ifaces.get("wlx9").and_then(|i| i.wifi.as_ref()?.power_save));
    assert_eq!(live_ps, Some(true), "no live power save of the added path");
    let stored = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Record::Wifi(st) = &feed.recv().await.expect("the live feed").rec {
                return st.clone();
            }
        }
    })
    .await
    .expect("no stored station sample");
    assert_eq!((stored.iface.as_str(), stored.power_save), ("wlx9", Some(true)));
}

/// Task 0463 (0457 review f1): the Wi-Fi tasks start with a Wi-Fi path or in auto mode. A run in
/// auto mode with no Wi-Fi path at start still needs them: a Wi-Fi path can join later.
#[tokio::test]
async fn the_wifi_tasks_start_in_auto_mode_also_with_no_wifi_path_at_start() {
    // (case, a Wi-Fi path at start, auto mode, tasks start)
    let rows = [
        ("auto mode, no Wi-Fi path at start", false, true, true),
        ("auto mode, a Wi-Fi path at start", true, true, true),
        ("explicit interfaces, a Wi-Fi path", true, false, true),
        ("explicit interfaces, no Wi-Fi path", false, false, false),
    ];
    for (case, wifi, auto, started) in rows {
        let d = tempfile::tempdir().unwrap();
        let (mut ctx, _stop) = ctx_on(d.path(), &["eth0"], Config::default()).await;
        if wifi {
            ctx.ifaces.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
        }
        ctx.hot_add = auto.then(crate::hot_add::SysNet::default);
        assert_eq!(crate::wifi_tasks::wifi_tasks_wanted(&ctx), started, "{case}");
    }
}
