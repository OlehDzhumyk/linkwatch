//! Tests of the API tabs, one file per tab of `web/api/`. The helpers (server, HTTP client,
//! fake run loop) are in `web/test_util.rs`.

mod canary;
mod control;
mod limits;
mod live;
mod report;
mod router;
mod sessions;
mod site;
#[cfg(feature = "ts")]
mod ts_bindings;

#[cfg(feature = "ts")]
pub(super) use ts_bindings::export_api_types;
