//! The JSON form of a report, as `analyze --json` and the web export write it.

use super::Report;
use crate::model::Verdict;
use serde::Serialize;
use std::collections::BTreeMap;

/// A report with its headline. The four headline fields have the names that `GET /api/report`
/// uses; the other fields are those of [`Report`].
#[derive(Serialize)]
pub struct ReportWithHeadline<'a> {
    verdict: Option<Verdict>,
    verdict_summary: String,
    verdict_code: &'static str,
    verdict_args: BTreeMap<String, String>,
    #[serde(flatten)]
    report: &'a Report,
}

/// Adds the headline of `report`, without a live verdict, as `verdict::headline` gives it.
pub fn with_headline(report: &Report) -> ReportWithHeadline<'_> {
    let h = crate::verdict::headline(report, None);
    ReportWithHeadline { verdict: h.verdict, verdict_summary: h.text, verdict_code: h.code, verdict_args: h.args, report }
}
