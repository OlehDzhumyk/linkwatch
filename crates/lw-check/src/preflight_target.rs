//! The check item `target network` (task 0442, docs/design/target-network.md §6).

use super::Item;
use lw_config::Config;
use lw_model::PathTarget;

pub(crate) fn items(_cfg: &Config, _now: &[PathTarget], _vpn: Option<&str>) -> Vec<Item> {
    Vec::new()
}

#[cfg(test)]
mod tests;
