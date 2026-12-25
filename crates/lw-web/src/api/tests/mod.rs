//! Tests of the API tabs, one file per tab of `web/api/`. The helpers (server, HTTP client,
//! fake run loop) are in `web/test_util.rs`.

mod canary;
mod cause; // task 0843
mod control;
mod guest_fields; // task 0840
mod guest_names; // task 0840
mod guest_routes; // task 0540
mod guest_texts; // task 0843
mod guest_view; // task 0486
mod level; // task 0431
mod limits;
mod live;
mod report;
mod router;
mod sessions;
mod site;
mod stats; // task 0522
#[cfg(feature = "ts")]
mod ts_bindings;

#[cfg(feature = "ts")]
pub(super) use ts_bindings::export_api_types;
