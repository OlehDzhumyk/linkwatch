//! What `check` prints for a broken site file (task 0446): `next_start` loads it, and its log line
//! goes to the output of `check`.

use super::*;
use std::fmt::{Debug, Write as _};
use tracing::field::{Field, Visit};
use tracing::span;

/// Keeps the text of every ERROR event.
#[derive(Clone, Default)]
struct Errors(Arc<Mutex<Vec<String>>>);

struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, _: &Field, value: &dyn Debug) {
        let _ = write!(self.0, "{value:?}");
    }
}

impl tracing::Subscriber for Errors {
    fn enabled(&self, m: &tracing::Metadata<'_>) -> bool {
        *m.level() == tracing::Level::ERROR
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut text = Text(String::new());
        event.record(&mut text);
        self.0.lock().unwrap().push(text.0);
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

#[test]
fn a_broken_site_file_gives_one_error_line_that_names_it_once() {
    let d = tempfile::tempdir().unwrap();
    let site = d.path().join("site.toml");
    std::fs::write(&site, "not a site [").unwrap();
    let mut cfg = test_config(d.path());
    cfg.site.file = Some(site.clone());
    // One stored session, so that `next_start` asks the start rule and loads the site.
    let stored = d.path().join("20261208T010203Z");
    std::fs::create_dir(&stored).unwrap();
    let meta = serde_json::json!({"v": SCHEMA_VERSION, "session": "20261208T010203Z", "started": "2026-12-08T01:02:03Z",
        "host": "h", "version": "0.13.0", "config": {}});
    std::fs::write(stored.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();

    let errors = Errors::default();
    tracing::subscriber::with_default(errors.clone(), || next_start(&cfg, &[]));
    let lines = errors.0.lock().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].matches(site.to_str().unwrap()).count(), 1, "{}", lines[0]);
}
