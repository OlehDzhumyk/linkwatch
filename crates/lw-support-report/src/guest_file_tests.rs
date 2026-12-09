//! G10 (task 0443 step 3, docs/design/web-pairing.md §12): a guests file next to the session data
//! never reaches the support pack, in any audience, language or format.

use super::*;
use std::path::{Path, PathBuf};

const HASH: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const NAME: &str = "guest-tablet-k7mq";

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden").join(name)
}

#[test]
#[expect(clippy::disallowed_methods, reason = "a test copies a fixture and writes a guests file; the pack reads no file")]
fn a_guests_file_never_reaches_the_pack() {
    let data = std::env::temp_dir().join(format!("lw-g10-{}-{}", std::process::id(), line!()));
    let session = data.join("session");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&session).unwrap();
    for e in std::fs::read_dir(golden("synthetic-dual-path")).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, session.join(p.file_name().unwrap())).unwrap();
    }
    let text = format!(
        "version = 1\nowner = \"{}\"\n\n[[credential]]\nname = \"{NAME}\"\nkind = \"view\"\nsecret_sha256 = \"{HASH}\"\ncreated = \"2026-12-20T18:00:00Z\"\nmade_by = \"scan\"\n",
        &HASH[..16]
    );
    // The data directory holds the file; a copy in the session directory is the worst case.
    for dir in [&data, &session] {
        std::fs::write(dir.join("web-guests.toml"), &text).unwrap();
    }
    let sv = lw_session::load(&session, &lw_session::LoadOpts::default()).expect("the session loads");
    let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
    for audience in [SupportAudience::Isp, SupportAudience::Landlord, SupportAudience::Admin] {
        for lang in [SupportLang::En, SupportLang::Uk] {
            let pack = build_pack(&input, &SupportOpts { audience, lang, ..Default::default() });
            let json = serde_json::to_string(&pack).unwrap();
            for (format, out) in
                [("text", &pack.short_text), ("md", &render_markdown(&pack)), ("html", &render_html(&pack)), ("json", &json)]
            {
                for secret in [HASH, &HASH[..16], NAME, "web-guests"] {
                    assert!(!out.contains(secret), "{audience:?} {lang:?} {format}: the pack holds {secret}");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&data);
}
