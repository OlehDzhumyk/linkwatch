//! Task 0521: the words of a host alert push, and the repeat rule across a restart.

use super::*;
use crate::config::{AlertLang, Config};
use crate::host_push;
use crate::live::Live;
use crate::model::SessionMeta;
use crate::tick::lang_of;
use std::path::Path;
use std::sync::Arc;

const NTP: &str = "clock lost NTP synchronization (spoils: cross-device compare and router-log matching)";

fn clock_start() -> EventKind {
    EventKind::host_alert(HostAlertKind::ClockUnsynced, NTP, None)
}

fn clock_cleared() -> EventKind {
    EventKind::Note { text: format!("{}clock_unsynced cleared: NTP synchronized again", host::ADVISOR_CLEARED_PREFIX) }
}

fn power_save_start(iface: &str) -> EventKind {
    EventKind::host_alert(HostAlertKind::WifiPowerSave, format!("{iface}: Wi-Fi power_save is ON"), Some(iface))
}

fn power_save_cleared(iface: &str) -> EventKind {
    EventKind::Note { text: format!("{}wifi_power_save cleared on {iface}: power_save is off again", host::ADVISOR_CLEARED_PREFIX) }
}

fn meta(session: &str) -> SessionMeta {
    serde_json::from_value(
        serde_json::json!({"v": 1, "session": session, "started": "2026-01-01T00:00:00Z", "host": "h", "version": "0", "config": {}}),
    )
    .unwrap()
}

/// One run of session `session` in `data`: it writes `events` and stops, as a service stop does.
async fn run_of(data: &Path, session: &str, events: &[EventKind]) {
    let (handle, _) = store::open(data, meta(session), &Config::default().storage, Live::new(), Arc::new(|| false)).await.unwrap();
    for ev in events {
        handle.send(Record::Event(ev.clone()));
    }
    handle.close(serde_json::json!({})).await.unwrap();
}

/// What a run of session `session` pushes for `events`: its `Told` is read at the start of the run.
fn pushed(data: &Path, session: &str, lang: Lang, events: &[EventKind]) -> Vec<notify::AlertMsg> {
    let mut told = host_push::Told::from_session(Some(&data.join(session)));
    host_push::pushes(events, lang, &mut told)
}

/// Every title, in both languages: words and the code in brackets, never the bare code.
#[test]
fn a_title_is_words_with_the_code_in_brackets_in_the_alert_language() {
    let rows: [(EventKind, &str, &str); 4] = [
        (clock_start(), "Clock lost NTP sync [clock_unsynced]", "Годинник втратив синхронізацію [clock_unsynced]"),
        (clock_cleared(), "Clock is in sync again [clock_unsynced]", "Годинник знову синхронізовано [clock_unsynced]"),
        (power_save_start("wlan9"), "Wi-Fi power save is on [wifi_power_save]", "Енергозбереження Wi-Fi увімкнено [wifi_power_save]"),
        (power_save_cleared("wlan9"), "Wi-Fi power save is off [wifi_power_save]", "Енергозбереження Wi-Fi вимкнено [wifi_power_save]"),
    ];
    for (ev, en, uk) in rows {
        let one = |lang| host_push::pushes(std::slice::from_ref(&ev), lang, &mut host_push::Told::default());
        assert_eq!(one(Lang::En).first().map(|m| m.title.as_str()), Some(en), "{ev:?}");
        assert_eq!(one(Lang::Uk).first().map(|m| m.title.as_str()), Some(uk), "{ev:?}");
    }
}

/// The body is words too, and the Ukrainian text has no Russian-only letter. The text names the interface.
#[test]
fn a_body_is_words_in_the_alert_language_and_the_ukrainian_is_not_russian() {
    let evs = [clock_start(), clock_cleared(), power_save_start("wlan9"), power_save_cleared("wlan9")];
    for ev in &evs {
        let uk = host_push::pushes(std::slice::from_ref(ev), Lang::Uk, &mut host_push::Told::default()).remove(0);
        let en = host_push::pushes(std::slice::from_ref(ev), Lang::En, &mut host_push::Told::default()).remove(0);
        assert!(uk.body.chars().any(|c| ('а'..='я').contains(&c)), "{}", uk.body);
        assert!(!format!("{}{}", uk.title, uk.body).contains(['\u{44b}', '\u{44d}', '\u{44a}', '\u{451}']), "Russian letter in {uk:?}");
        assert!(en.body.is_ascii() && !en.body.contains("power_save"), "an English body without the raw code: {}", en.body);
        assert_ne!(uk.body, en.body);
    }
    let ps = host_push::pushes(&[power_save_start("wlan9")], Lang::Uk, &mut host_push::Told::default()).remove(0);
    assert!(ps.body.starts_with("wlan9: "), "{}", ps.body);
}

/// Without `[alerts] lang` the config says English, and so does the push.
#[test]
fn with_no_lang_set_the_push_is_english() {
    let lang = lang_of(Config::default().alerts.lang);
    assert_eq!(Config::default().alerts.lang, AlertLang::En);
    let m = host_push::pushes(&[clock_start()], lang, &mut host_push::Told::default()).remove(0);
    assert_eq!(m.title, "Clock lost NTP sync [clock_unsynced]");
}

/// Two runs of one session, `ClockUnsynced` active in both: one push. A new condition after the
/// restart still pushes, and so does the same condition in another session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_alert_that_was_active_before_a_restart_does_not_push_again() {
    let d = tempfile::tempdir().unwrap();
    let first = pushed(d.path(), "s1", Lang::En, &[clock_start()]);
    assert_eq!(first.len(), 1, "the first run tells the user");
    run_of(d.path(), "s1", &[clock_start()]).await;

    // The service restarts: the same session, the clock is still not in sync.
    let again = pushed(d.path(), "s1", Lang::En, &[clock_start()]);
    assert!(again.is_empty(), "no second push after the restart: {again:?}");
    // A new condition after the restart is new to the user.
    let ps = pushed(d.path(), "s1", Lang::En, &[clock_start(), power_save_start("wlan9")]);
    assert_eq!(ps.iter().map(|m| m.key.as_str()).collect::<Vec<_>>(), ["advisor:wifi_power_save:wlan9"]);
    // Another session is another story.
    assert_eq!(pushed(d.path(), "s2", Lang::En, &[clock_start()]).len(), 1);
}

/// The clear of a condition that went on after the restart still pushes, once; the push of a clear
/// that the earlier run sent does not come again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cleared_push_comes_once_across_a_restart() {
    let d = tempfile::tempdir().unwrap();
    run_of(d.path(), "s1", &[clock_start()]).await;
    let cleared = pushed(d.path(), "s1", Lang::En, &[clock_start(), clock_cleared()]);
    assert_eq!(cleared.len(), 1, "the start is told; the clear is new: {cleared:?}");
    assert!(cleared[0].title.contains("in sync again"), "{cleared:?}");

    run_of(d.path(), "s1", &[clock_start(), clock_cleared()]).await;
    let after = pushed(d.path(), "s1", Lang::En, &[clock_start(), clock_cleared()]);
    assert!(after.is_empty(), "start and clear were both told: {after:?}");
}

/// A flap inside one run: on, off, on. The first on and the off push; the second on does not.
#[test]
fn a_flap_in_one_run_pushes_the_start_and_the_clear_once() {
    let mut told = host_push::Told::default();
    let keys = |evs: &[EventKind], told: &mut host_push::Told| host_push::pushes(evs, Lang::En, told).len();
    assert_eq!(keys(&[clock_start()], &mut told), 1);
    assert_eq!(keys(&[clock_cleared()], &mut told), 1);
    assert_eq!(keys(&[clock_start()], &mut told), 0, "a return in the same session is silent");
}

/// Events that are not a host alert tell nothing: a network outage alert has its own keys and
/// this rule never touches it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_host_alerts_count_as_told() {
    let d = tempfile::tempdir().unwrap();
    let note = EventKind::Note { text: "router WAN uptime reset (500s -> 3s)".into() };
    run_of(d.path(), "s1", &[note.clone(), EventKind::Note { text: "outage: all paths".into() }]).await;
    assert_eq!(pushed(d.path(), "s1", Lang::En, &[clock_start(), note]).len(), 1);
}
