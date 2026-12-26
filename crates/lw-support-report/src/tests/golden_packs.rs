//! The pack of every golden session (task 0369): for each audience and language, the ask codes and
//! a hash of each format (short text, Markdown, HTML, JSON), against
//! `testdata/golden/<name>/pack-hashes.txt`. A refactor of the pack must not change one byte of
//! its output. Set `LINKWATCH_UPDATE_GOLDEN=1` to rewrite the files; then explain each changed line.
//! A committed fixture without the file fails; a `local-*` fixture without it is skipped (its file
//! is written in update mode and never committed).

use super::*;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const FILE: &str = "pack-hashes.txt";
const LANGS: [SupportLang; 2] = [SupportLang::En, SupportLang::Uk];

fn golden_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden")
}

/// FNV-1a, 64 bit: the same value on every host and every Rust release.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// One line per audience and language: the hash of each format, then the ask codes. `asks=` is last:
/// a word like "access" in an ask code directly before a hash looks like a key to a secret scan.
fn pack_lines(sv: &SessionResult) -> String {
    let input = SupportInput { sessions: std::slice::from_ref(sv), site: None, router_audit: None, cve: None, router_log: &[] };
    let mut out = String::new();
    for audience in AUDIENCES {
        for lang in LANGS {
            let mut pack =
                build_pack(&input, &SupportOpts { audience, lang, redaction: Some(RedactionLevel::Standard), ..Default::default() });
            pack.generated_at = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
            let asks: Vec<&str> = pack.asks.iter().map(|a| a.code.as_str()).collect();
            let _ = write!(out, "{audience:?} {lang:?}");
            let json = serde_json::to_string(&pack).unwrap();
            for (format, text) in
                [("text", &pack.short_text), ("md", &render_markdown(&pack)), ("html", &render_html(&pack)), ("json", &json)]
            {
                let _ = write!(out, " {format}={:016x}", fnv1a(text));
            }
            let _ = writeln!(out, " asks={}", asks.join(","));
        }
    }
    out
}

#[test]
#[expect(clippy::disallowed_methods, reason = "a test reads the golden fixtures; the pack itself reads no file")]
fn the_pack_of_every_golden_session_is_unchanged() {
    let update = std::env::var("LINKWATCH_UPDATE_GOLDEN").is_ok_and(|v| v == "1");
    let mut dirs: Vec<PathBuf> =
        std::fs::read_dir(golden_root()).expect("testdata/golden is missing").filter_map(|e| e.ok()).map(|e| e.path()).collect();
    dirs.retain(|d| d.join("meta.json").is_file());
    dirs.sort();
    let (mut failures, mut checked) = (Vec::new(), 0);
    for dir in dirs {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let path = dir.join(FILE);
        let local = name.starts_with("local-");
        if local && !update && !path.is_file() {
            continue;
        }
        let sv = lw_session::load(&dir, &lw_session::LoadOpts::default()).expect("golden session loads");
        let actual = pack_lines(&sv);
        checked += 1;
        if update {
            std::fs::write(&path, &actual).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
            continue;
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_default();
        if expected != actual {
            failures.push(format!("golden session `{name}`: {FILE} differs.\nexpected:\n{expected}actual:\n{actual}"));
        }
    }
    assert!(checked > 0, "no golden session was checked");
    assert!(
        failures.is_empty(),
        "{}\nIf the change is intended, run with LINKWATCH_UPDATE_GOLDEN=1 and explain each line.",
        failures.join("\n")
    );
}
