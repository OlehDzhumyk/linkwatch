//! Tests of the API tabs, one file per tab of `web/api/`. The helpers (server, HTTP client,
//! fake run loop) are in `web/test_util.rs`.

mod control;
mod limits;
mod live;
mod report;
mod router;
mod sessions;
mod site;
mod ts_bindings;

#[cfg(feature = "ts")]
pub(super) use ts_bindings::export_api_types;
