//! Tests that run the analyzer on whole sessions: the golden fixtures, loaded through
//! [`super::load`], and the perf runs. They read files, the environment and the clock, so they
//! live here on the service side and not in the pure core (ADR 0007, task 0115). Both files
//! start with `use super::*`: the imports below are what they use.

use crate::analyze::*;
use crate::model::*;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::BTreeMap;

pub(crate) mod golden_tests;
mod perf_tests;
mod v6_read_cost_tests;

/// TEMPORARY (task 0462): prints the read cost on the CI host as a failure; reverted after one run.
#[test]
fn v6_read_cost_on_the_ci_host() {
    panic!("v6 read cost (dev profile, CI host): {}", v6_read_cost_tests::measure());
}
