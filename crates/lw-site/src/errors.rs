//! The TOML errors of the site file: the line, a known key and a fixed text. The rule is
//! `lw_config::toml_text`, the one of the main configuration.

use lw_config::toml_text::{Format, describe};

/// Each key and table name of the site file. An error names only these. A test compares the list
/// with the reader.
pub(crate) const KEYS: &[&str] = &[
    "address",
    "at",
    "bssids",
    "building",
    "depth_m",
    "doors",
    "fixed",
    "floor",
    "from",
    "hours",
    "id",
    "kind",
    "label",
    "mac",
    "material",
    "name",
    "note",
    "notes",
    "plan",
    "point",
    "points",
    "poly",
    "rect",
    "rooms",
    "swing",
    "thickness_cm",
    "to",
    "type",
    "unit_type",
    "units",
    "walls",
    "width_m",
];

/// Each word that `kind`, `material` and `swing` take. The same test compares it with the reader.
pub(crate) const VALUES: &[&str] = &[
    "ap", "balcony", "booster", "brick", "concrete", "double", "drywall", "exit", "fire", "glass", "interior", "left", "other", "probe",
    "right", "room", "router", "sliding", "wood",
];

/// `text` is not TOML, or a key or a value is wrong.
pub(crate) fn toml_error(text: &str, e: &toml::de::Error) -> anyhow::Error {
    const FORMAT: Format = Format { keys: KEYS, values: VALUES, unknown: None, missing: None };
    anyhow::anyhow!(describe(text, e.span().map(|s| s.start), e.message(), &FORMAT))
}
