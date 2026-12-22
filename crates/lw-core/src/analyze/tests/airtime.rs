//! Task 0548: a survey without an RX or TX counter is not a survey with 0 % RX or TX. The records
//! are JSON lines, as the store has them.

use super::*;

/// A Wi-Fi path with one channel load of 60 % busy for each of `shares` (the JSON of the RX and TX
/// fields), and a stall on an idle link beside each one when `stalls`.
fn wifi_report(shares: &[&str], stalls: bool) -> Report {
    path_report(shares, if stalls { 240.0 } else { 3.0 }, |_| {})
}

/// [`wifi_report`] with stalls, whose samples `tune` changes.
fn stalls_report(shares: &[&str], tune: impl Fn(&mut Sample)) -> Report {
    path_report(shares, 240.0, tune)
}

fn path_report(shares: &[&str], rtt_ms: f64, tune: impl Fn(&mut Sample)) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for (i, share) in shares.iter().enumerate() {
        let t = t0 + Duration::seconds(10 * i as i64);
        let mut rec = samp("wlo1", IfaceRole::Wifi, PathState::Ok, rtt_ms);
        if let Record::Sample(s) = &mut rec {
            tune(s);
        }
        a.push(&env(t, rec));
        let line = format!(r#"{{"type":"channel_load","iface":"wlo1","freq_mhz":2437,"busy_pct":60.0,{share}"interval_ms":10000}}"#);
        a.push(&env(t, serde_json::from_str(&line).unwrap_or_else(|e| panic!("{line}: {e}"))));
    }
    a.finish(&[])
}

/// The airtime findings: code and text.
fn airtime(r: &Report) -> Vec<(&str, &str)> {
    r.findings_msg.iter().filter(|m| m.code.starts_with("f_airtime")).map(|m| (m.code.as_str(), m.text.as_str())).collect()
}

#[test]
fn an_unknown_rx_share_is_not_zero_and_gives_no_airtime_finding() {
    const HIGH: &str = r#""rx_pct":40.0,"tx_pct":1.0,"#;
    const ZERO: &str = r#""rx_pct":0.0,"tx_pct":0.0,"#;
    // (case, RX and TX of each reading, RX median, airtime finding)
    let rows: [(&str, [&str; 3], Option<f64>, bool); 7] = [
        ("numbers, as in an old file", [HIGH; 3], Some(40.0), true),
        ("measured zero", [ZERO; 3], Some(0.0), false),
        ("both absent", [""; 3], None, false),
        ("both null", [r#""rx_pct":null,"tx_pct":null,"#; 3], None, false),
        ("only TX known", [r#""tx_pct":50.0,"#; 3], None, false),
        ("only RX known", [r#""rx_pct":40.0,"#; 3], Some(40.0), true),
        ("one reading of three knows RX", ["", HIGH, ""], Some(40.0), true),
    ];
    for (case, shares, rx, finding) in rows {
        let r = wifi_report(&shares, false);
        let wifi = r.ifaces.iter().find(|i| i.iface == "wlo1").unwrap();
        assert_eq!((wifi.busy_med, wifi.rx_busy_med), (Some(60.0), rx), "{case}");
        assert_eq!(!airtime(&r).is_empty(), finding, "{case}: {:?}", airtime(&r));
    }
}

/// Task 0628: "stalls on idle local link" needs bytes that were read. `None` is not 0 bytes, also when
/// only one direction was not read: then nobody knows that this computer had little traffic.
#[test]
fn unread_traffic_is_not_an_idle_link() {
    let rows = [("0 bytes, read", Some(0), Some(0), true), ("not read", None, None, false), ("only one read", Some(0), None, false)];
    for (case, rx, tx, finding) in rows {
        let r = stalls_report(&[""; 3], |s| (s.rx_delta, s.tx_delta) = (rx, tx));
        assert_eq!(!airtime(&r).is_empty(), finding, "{case}: {:?}", airtime(&r));
    }
}

/// Stalls beside a busy channel prove the finding without the RX share. The text then has no RX.
#[test]
fn a_stall_finding_names_only_the_known_shares() {
    let end = "stalls on idle local link) — other wireless devices are occupying the channel";
    let rows = [
        (r#""rx_pct":0.0,"tx_pct":0.0,"#, "f_airtime", format!("wlo1: Wi-Fi airtime saturation (median busy 60%, RX 0%, 3 {end}")),
        ("", "f_airtime_no_rx", format!("wlo1: Wi-Fi airtime saturation (median busy 60%, 3 {end}")),
    ];
    for (share, code, text) in rows {
        assert_eq!(airtime(&wifi_report(&[share; 3], true)), [(code, text.as_str())]);
    }
}
