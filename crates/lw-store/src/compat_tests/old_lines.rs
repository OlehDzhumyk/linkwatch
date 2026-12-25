//! Stored lines and files read back: the values stay, the line keeps its bytes and its place.

use super::*;

/// Tasks 0557, 0558: a scan line of a version without the BSS Load values and the reason reads as "not known" and is
/// written back byte for byte.
#[test]
fn a_scan_line_without_bss_load_and_reason_reads_and_writes_back_unchanged() {
    let old = r#"{"v":1,"run":"r","seq":9,"ts":"2026-03-01T12:00:00Z","mono_ns":3,"type":"scan","iface":"wlo1","bss":[{"bssid":"02:00:00:00:00:01","ssid":"net-a","freq_mhz":5180,"channel":36,"width_mhz":80,"signal_dbm":-50.5,"seen_ms_ago":7,"associated":true,"security":"WPA2","wps":true,"pmf":"none"},{"bssid":"02:00:00:00:00:02","freq_mhz":2412}],"fresh":true}"#;
    let env: Envelope = serde_json::from_str(old).unwrap();
    let Record::Scan(s) = &env.rec else { panic!("{old}") };
    assert!(s.bss.iter().all(|b| b.bss_load_stations.is_none() && b.bss_load_util_255.is_none()), "{s:?}");
    assert_eq!(s.reason, None);
    assert_eq!(serde_json::to_string(&env).unwrap(), old);
}

/// Task 0548: an old channel load line (both shares are numbers) and a line without a share read as
/// they are and are written back byte for byte. `null` reads as not known.
#[test]
fn a_channel_load_line_keeps_a_number_and_an_absent_share() {
    let line = |shares: &str| {
        format!(
            r#"{{"v":1,"run":"r","seq":9,"ts":"2026-03-01T12:00:00Z","mono_ns":3,"type":"channel_load","iface":"wlo1","freq_mhz":5180,"busy_pct":20.5,{shares}"interval_ms":10000}}"#
        )
    };
    // (RX and TX in the file, read as, written back as)
    let rows = [
        (r#""rx_pct":10.5,"tx_pct":0.0,"#, (Some(10.5), Some(0.0)), r#""rx_pct":10.5,"tx_pct":0.0,"#),
        (r#""rx_pct":10.5,"#, (Some(10.5), None), r#""rx_pct":10.5,"#),
        (r#""tx_pct":1.5,"#, (None, Some(1.5)), r#""tx_pct":1.5,"#),
        ("", (None, None), ""),
        (r#""rx_pct":null,"tx_pct":null,"#, (None, None), ""),
    ];
    for (stored, want, written) in rows {
        let env: Envelope = serde_json::from_str(&line(stored)).unwrap();
        let Record::ChannelLoad(c) = &env.rec else { panic!("{stored}") };
        assert_eq!((c.rx_pct, c.tx_pct, c.busy_pct), (want.0, want.1, 20.5), "{stored}");
        assert_eq!(serde_json::to_string(&env).unwrap(), line(written));
    }
}

/// Task 0226 (spec path-trace §5.3 rule 3): one pinned line of each new kind loads, and an older
/// reader that does not know a kind keeps the line as `unknown`.
#[test]
fn a_pinned_path_trace_and_pmtu_line_load() {
    let trace = r#"{"v":1,"run":"r","seq":7,"ts":"2026-03-01T12:00:00Z","mono_ns":1,"type":"event","kind":"path_trace","iface":"eth0","trigger":"incident","onset":"2026-03-01T11:59:57Z","state":"wan_down","target":"192.0.2.1","stop":"silent","duration_ms":4100,"hops":[{"ttl":1,"class":"gateway","sent":3,"answered":3,"kind":"time_exceeded","rtt_ms":1.2},{"ttl":2,"class":"public","addr":"192.0.2.9","sent":3,"answered":1,"other":true},{"ttl":3,"class":"none","sent":3,"answered":0}]}"#;
    let pmtu = r#"{"v":1,"run":"r","seq":8,"ts":"2026-03-01T12:00:00Z","mono_ns":2,"type":"event","kind":"pmtu","iface":"eth0","trigger":"deep_start","target_role":"internet","sizes":[{"size":1500,"sent":3,"answered":0,"frag_needed_mtu":1492},{"size":1492,"sent":3,"answered":3}]}"#;
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(trace) else {
        panic!("{trace}")
    };
    assert_eq!((t.stop, t.hops.len(), t.hops[1].addr, t.hops[1].other), (TraceStop::Silent, 3, Some(Ipv4Addr::new(192, 0, 2, 9)), true));
    assert_eq!((t.hops[0].class, t.hops[0].addr, t.hops[2].class), (HopClass::Gateway, None, HopClass::None));
    assert_eq!(t.error, None, "a line of an older session has no error");
    let Ok(Envelope { rec: Record::Event(EventKind::Pmtu(p)), .. }) = serde_json::from_str::<Envelope>(pmtu) else { panic!("{pmtu}") };
    assert_eq!((p.sizes[0].frag_needed_mtu, p.sizes[0].local_emsgsize, p.sizes[1].answered), (Some(1492), false, 3));
    // A newer value of an enum reads as `other`, not as an error.
    let newer = trace.replace("\"silent\"", "\"from_a_newer_version\"");
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(&newer) else {
        panic!("{newer}")
    };
    assert_eq!(t.stop, TraceStop::Other);
    // Review 0483 r1 f5b: the code of a failed trace.
    let failed = trace.replace("\"stop\":\"silent\"", "\"stop\":\"error\",\"error\":\"permission\"");
    let Ok(Envelope { rec: Record::Event(EventKind::PathTrace(t)), .. }) = serde_json::from_str::<Envelope>(&failed) else {
        panic!("{failed}")
    };
    assert_eq!((t.stop, t.error.as_deref()), (TraceStop::Error, Some("permission")));
}

/// Task 0626: a set in `meta.json` and a `signals` event in the middle of a session are read back as they
/// were written, and the lines on both sides of the event too.
#[test]
fn a_signals_event_in_the_middle_of_a_session_keeps_its_place() {
    let tmp = tempfile::tempdir().unwrap();
    let meta = SessionMeta { signals: Some(signals()), ..crate::synth::meta("s", at()) };
    let mut s = crate::synth::SynthSession::create(tmp.path(), &meta, at()).unwrap();
    let mut later = signals();
    later.missing.insert(Signal::WifiId, SignalMissing::Permission);
    let events = [EventKind::Note { text: text() }, EventKind::Signals(later), EventKind::SuspendGap { secs: 1.0 }];
    for (i, ev) in (1..).zip(&events) {
        s.write(at() + chrono::TimeDelta::seconds(i), vec![Record::Event(ev.clone())]);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();

    let read: Vec<Record> = crate::read::iter(&dir, Stream::Events).map(|e| e.rec).collect();
    assert_eq!(read, events.map(Record::Event));
    let stored: SessionMeta = crate::read::read_json_file(&dir.join(crate::META_FILE)).unwrap();
    assert_eq!(stored.signals, Some(signals()), "the event does not change the set of the start");
}
