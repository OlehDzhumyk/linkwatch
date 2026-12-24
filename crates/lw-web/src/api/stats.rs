//! Statistics view (task 0429, docs/design/canary-mark-and-stats.md §2.2 rule 3):
//! `GET /api/stats?period=day|week|month|all&end=YYYY-MM-DD`, from the daily summaries of every
//! session (`lw_session::stats`, the one aggregation). The read rule of the other report routes.
//! A reader that is not the owner gets a MAC-form path name as its alias (task 0528).

use super::guest_names::Reader;
use super::guest_view::{aliased_json_for, answer};
use super::{ApiError, ApiResult, blocking};
use crate::session::stats::{self, Period};
use crate::{AppState, Role};
use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct StatsQuery {
    period: Option<String>,
    end: Option<String>,
}

/// `GET /api/stats`: `period` defaults to `week`, `end` to `Summaries::default_end`
/// (today while the period that ends today still holds the last summary day, else that day).
pub(super) async fn stats_get(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<StatsQuery>) -> ApiResult {
    let bad = |m: &str| ApiError(StatusCode::BAD_REQUEST, m.into());
    let period = match q.period.as_deref() {
        None => Period::Week,
        Some(p) => Period::parse(p).ok_or_else(|| bad("period must be day, week, month or all"))?,
    };
    let end = match q.end.as_deref() {
        None => None,
        Some(e) => Some(NaiveDate::parse_from_str(e, "%Y-%m-%d").map_err(|_| bad("end must be YYYY-MM-DD"))?),
    };
    let dir = st.data_dir.clone();
    let body = blocking(&st, move || {
        let all = stats::load(&dir);
        let end = end.or_else(|| all.default_end(period)).unwrap_or_else(|| chrono::Utc::now().date_naive());
        stats::stats(&all, period, end)
    })
    .await?;
    let reader = Reader::of(&st, role).await;
    let of = reader.clone();
    Ok(answer(&reader, move || aliased_json_for(&body, &of)).await)
}
