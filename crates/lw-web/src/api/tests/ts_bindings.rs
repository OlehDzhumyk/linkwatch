//! The TypeScript bindings in `src/web/ui/src/api/` match the API types.

use crate::api::ErrorResponse;
use crate::api::control::{ControlResponse, ControlSessionResponse};
use crate::api::limits::Limits;
use crate::api::live::{EventsResponse, MinutesResponse, ScanResponse, SpeedResponse, StatusResponse};
use crate::api::report_types::ReportResponse;
use crate::api::sessions::{SessionEventsResponse, SessionsResponse};
use crate::api::site::{PlanResponse, SiteResponse};
use crate::model::{Envelope, Record};
use std::path::Path;

/// Writes the bindings of every type that the API returns into `dir`. The one list of those types:
/// this test and the compat check (`api/compat_tests.rs`) read their own export of it.
pub(in crate::api) fn export_api_types(dir: &Path) {
    use ts_rs::TS;

    let cfg = ts_rs::Config::from_env().with_out_dir(dir);
    ErrorResponse::export_all(&cfg).unwrap();
    Limits::export_all(&cfg).unwrap();
    StatusResponse::<'static>::export_all(&cfg).unwrap();
    MinutesResponse::<'static>::export_all(&cfg).unwrap();
    EventsResponse::<'static>::export_all(&cfg).unwrap();
    SessionEventsResponse::export_all(&cfg).unwrap();
    SpeedResponse::<'static>::export_all(&cfg).unwrap();
    ScanResponse::<'static>::export_all(&cfg).unwrap();
    SiteResponse::<'static>::export_all(&cfg).unwrap();
    SessionsResponse::export_all(&cfg).unwrap();
    PlanResponse::export_all(&cfg).unwrap();
    ControlResponse::export_all(&cfg).unwrap();
    ControlSessionResponse::export_all(&cfg).unwrap();
    crate::api::undo::UndoSwitch::export_all(&cfg).unwrap(); // task 0573
    crate::api::level::LevelResponse::export_all(&cfg).unwrap(); // task 0431
    ReportResponse::export_all(&cfg).unwrap();
    crate::router::RouterAudit::export_all(&cfg).unwrap();
    crate::router::CveLookupResponse::export_all(&cfg).unwrap();
    crate::router::advice::AdviceResponse::export_all(&cfg).unwrap();
    crate::compare::CompareReport::export_all(&cfg).unwrap();
    crate::support_report::SupportPack::export_all(&cfg).unwrap();
    crate::session::evidence::EvidenceListBody::export_all(&cfg).unwrap(); // task 0427 part b
    crate::session::evidence::EvidenceViewBody::export_all(&cfg).unwrap();
    crate::session::stats::Stats::export_all(&cfg).unwrap(); // task 0429
    crate::api::marks::MarkResponse::export_all(&cfg).unwrap(); // task 0428
    crate::api::marks::MarksResponse::export_all(&cfg).unwrap();
    crate::api::pair::WaitingDevice::export_all(&cfg).unwrap(); // task 0569
    crate::api::pair::Rejected::export_all(&cfg).unwrap();
    crate::api::pair::ApproveRefused::export_all(&cfg).unwrap(); // task 0571
    crate::api::credentials::DeviceKey::export_all(&cfg).unwrap();
    crate::api::credentials::Revoked::export_all(&cfg).unwrap();
    crate::api::home::HomeResponse::export_all(&cfg).unwrap(); // task 0571
    // The live feed (SSE) sends envelopes; `Record` is inlined there (flattened) but exported too.
    Envelope::export_all(&cfg).unwrap();
    Record::export_all(&cfg).unwrap();
}

/// Every file in src/web/ui/src/api/ is a binding of a type the API returns, and every such
/// binding is there. `cargo test` rewrites the bindings (ts-rs export tests) and CI fails on
/// `git diff` or untracked files. This test catches what those cannot: a stale file left
/// behind after a type was renamed or removed.
#[test]
fn ts_bindings_match_api_types() {
    use std::collections::BTreeSet;

    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.extension().is_some_and(|x| x == "ts") {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    fn files(root: &Path) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        walk(root, root, &mut out);
        out
    }

    let tmp = tempfile::tempdir().unwrap();
    export_api_types(tmp.path());

    let want = files(tmp.path());
    let have = files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/web/ui/src/api"));
    assert!(want.contains("Envelope.ts") && want.contains("StatusResponse.ts"), "{want:?}");
    let missing: Vec<_> = want.difference(&have).collect();
    let stale: Vec<_> = have.difference(&want).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "src/web/ui/src/api is out of date: missing {missing:?}, stale {stale:?}. \
         Run `cargo test`, delete stale files, run `npm run build` and commit."
    );
}
